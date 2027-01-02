//! Letting a program in, what it may do then, and stopping it.

use std::collections::BTreeMap;

use async_trait::async_trait;
use futures_util::FutureExt;
use jiff::SignedDuration;
use openmind_contract::accounts::{ResetSecondFactor, SignOutPerson};
use openmind_contract::agents::{
    AccessAsked, AccessInfo, AddProgram, AgentAllowed, AllowAgent, ApiKeyMade, CreateApiKey,
    EndGrant, GetAccessAsked, Grants, ProgramInfo, RemoveProgram, ReturnPlace, StopAgents,
};
use openmind_contract::instructors::ListStaff;
use openmind_contract::pay::GetMyPay;
use openmind_contract::sign_in::{
    AuthenticatorStarted, ConfirmAuthenticator, SetPassword, StartAuthenticator,
};
use openmind_core::agent::{COMMAND_LINE, Program};
use openmind_core::totp;
use openmind_ports::http::Url;
use openmind_ports::outside_sign_in::{CodeExchange, OutsideSignIn};
use openmind_ports::programs::Programs;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use serde_json::{Value, json};

use super::cards::{no_apps, no_cards, no_old_systems};
use super::office::{ANA, BO, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::action::Said;
use crate::agents::oauth::{Reply, about_server, give_token, take_back};
use crate::agents::{ListGrants, ListPrograms};
use crate::before::{Services, before};
use crate::sign_in::caller;
use openmind_testkit::robots::MadeUpRobots;
use openmind_testkit::rooms::LiveHouse;
use openmind_testkit::texts::Phones;
use openmind_testkit::videos::VideoShelf;

const HERE: &str = "https://studio.example";
const BACK: &str = "https://assistant.example/back";
const SELF: &str = "https://assistant.example/client.json";
// From RFC 7636, appendix B.
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";

type Pairs = BTreeMap<String, String>;

/// The site of the program, and nothing else.
struct Site(Result<Program, FaultKind>);

#[async_trait(?Send)]
impl Programs for Site {
    async fn describe(&self, address: Url) -> Result<Program, ServiceFault> {
        assert_eq!(address.as_str(), SELF);
        self.0.clone().map_err(|kind| ServiceFault {
            service: Service::Program,
            step: Step("program.describe"),
            kind,
            status: None,
            code: None,
            retry_after: None,
        })
    }
}

#[async_trait(?Send)]
impl OutsideSignIn for Site {
    async fn exchange(&self, _exchange: &CodeExchange) -> Result<Secret, ServiceFault> {
        unreachable!("nobody signs in here")
    }
}

fn helper() -> Program {
    Program {
        id: SELF.to_owned(),
        name: "Helper".to_owned(),
        returns: vec![BACK.to_owned()],
    }
}

fn asked(program: &str) -> GetAccessAsked {
    GetAccessAsked {
        client_id: program.to_owned(),
        redirect_uri: BACK.to_owned(),
        ..GetAccessAsked::example()
    }
}

fn yes(program: &str) -> AllowAgent {
    AllowAgent {
        asked: asked(program),
        ..AllowAgent::example()
    }
}

fn after_the_mark(address: &str) -> Pairs {
    let (_, pairs) = address.split_once('?').unwrap();
    serde_urlencoded::from_str(pairs).unwrap()
}

fn form(pairs: &[(&str, &str)]) -> String {
    serde_urlencoded::to_string(pairs).unwrap()
}

fn field(reply: &Reply, name: &str) -> String {
    reply.body[name].as_str().unwrap_or_default().to_owned()
}

impl Office {
    /// A program that Ana wrote down.
    fn program(&self) -> String {
        let info: ProgramInfo = read(self.act(ANA, &AddProgram::example()));
        info.client_id
    }

    fn asks(&self, person: u8, asked: &GetAccessAsked) -> Outcome {
        let input = serde_json::to_string(asked).unwrap();
        self.ask::<GetAccessAsked>(
            person,
            Sent {
                input: Input::Json(&input),
                idempotency_key: None,
            },
        )
    }

    /// The code that a person's yes gives.
    fn code(&self, person: u8, yes: &AllowAgent) -> String {
        let allowed: AgentAllowed = read(self.act(person, yes));
        after_the_mark(allowed.address.0.reveal())["code"].clone()
    }

    fn oauth(&self, pairs: &[(&str, &str)]) -> Reply {
        let ask = Ask {
            now: self.now,
            ..self.studio.ask(&Actor::Visitor)
        };
        give_token(&self.studio.store, &ask, &form(pairs)).unwrap()
    }

    fn exchange(&self, program: &str, code: &str) -> Reply {
        self.oauth(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("client_id", program),
            ("redirect_uri", BACK),
            ("code_verifier", VERIFIER),
            ("resource", "https://studio.example/mcp"),
        ])
    }

    fn refresh(&self, program: &str, token: &str) -> Reply {
        self.oauth(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", token),
            ("client_id", program),
        ])
    }

    fn whose(&self, token: &str) -> Actor {
        let at = (self.now, HERE);
        caller(&self.studio.store, Some(token), at).unwrap().actor
    }

    fn connected(&self, person: u8) -> (String, Reply) {
        let program = self.program();
        let code = self.code(person, &yes(&program));
        let tokens = self.exchange(&program, &code);
        assert_eq!(tokens.status, 200, "{tokens:?}");
        (program, tokens)
    }
}

fn info(outcome: Outcome) -> AccessInfo {
    match read(outcome) {
        AccessAsked::Ask(info) => info,
        AccessAsked::Back { address } => panic!("sent back to {address}"),
    }
}

#[test]
fn a_person_sees_who_asks_and_for_what() {
    let office = Office::open();
    let seen = info(office.asks(ANA, &asked(&office.program())));
    assert_eq!((seen.program.as_str(), seen.site), ("Our assistant", None));
    let host = "assistant.example".to_owned();
    assert_eq!(seen.returns_to, ReturnPlace::Site { host });
    assert_eq!(seen.scopes, [ApiScope::ReadStudio, ApiScope::Draft]);
    let no = after_the_mark(&seen.refuse_address);
    let expected = [("error", "access_denied"), ("iss", HERE), ("state", "abc")];
    assert_eq!(
        no,
        expected.map(|(a, b)| (a.to_owned(), b.to_owned())).into()
    );
}

#[test]
fn a_client_is_asked_only_for_what_is_of_use_to_a_client() {
    let office = Office::open();
    let all = GetAccessAsked {
        scope: None,
        ..asked(&office.program())
    };
    let own = [
        ApiScope::ReadPublic,
        ApiScope::MySchedule,
        ApiScope::BookForMe,
    ];
    assert_eq!(info(office.asks(BO, &all)).scopes, own);
    assert!(info(office.asks(ANA, &all)).scopes.len() > 5);
}

#[test]
fn nobody_is_sent_to_an_address_that_the_program_did_not_name() {
    let office = Office::open();
    let program = office.program();
    let elsewhere = GetAccessAsked {
        redirect_uri: "https://thief.example/back".to_owned(),
        // Also wrong, but it must not be told there.
        response_type: None,
        ..asked(&program)
    };
    let unknown = Some(ProblemCode::UnknownProgram);
    assert_eq!(code(office.asks(ANA, &elsewhere)), unknown);
    assert_eq!(code(office.asks(ANA, &asked("apc_1"))), unknown);
    assert!(
        office
            .act(
                ANA,
                &RemoveProgram {
                    client_id: program.clone()
                }
            )
            .is_ok()
    );
    assert_eq!(code(office.asks(ANA, &asked(&program))), unknown);
}

#[test]
fn a_program_that_asks_in_a_wrong_way_is_told_so() {
    let office = Office::open();
    let good = asked(&office.program());
    let text = |text: &str| Some(text.to_owned());
    let wrong = [
        (
            "unsupported_response_type",
            GetAccessAsked {
                response_type: text("token"),
                ..good.clone()
            },
        ),
        (
            "invalid_request",
            GetAccessAsked {
                code_challenge_method: text("plain"),
                ..good.clone()
            },
        ),
        (
            "invalid_request",
            GetAccessAsked {
                code_challenge: None,
                ..good.clone()
            },
        ),
        (
            "invalid_target",
            GetAccessAsked {
                resource: text("https://another.example/mcp"),
                ..good.clone()
            },
        ),
        (
            "invalid_scope",
            GetAccessAsked {
                scope: text("offline_access"),
                ..good
            },
        ),
    ];
    for (word, asked) in wrong {
        let AccessAsked::Back { address } = read(office.asks(ANA, &asked)) else {
            panic!("{word}");
        };
        assert!(address.starts_with(BACK));
        assert_eq!(after_the_mark(&address)["error"], word);
        let allow = AllowAgent {
            asked,
            ..AllowAgent::example()
        };
        let refused = code(office.act(ANA, &allow));
        assert_eq!(refused, Some(ProblemCode::UnreadableRequest));
    }
}

#[test]
fn a_yes_gives_a_token_with_what_was_chosen_and_no_more() {
    let office = Office::open();
    let (_, tokens) = office.connected(ANA);
    assert_eq!(tokens.body["expires_in"], json!(3600));
    assert_eq!(tokens.body["scope"], json!("read_studio draft"));
    let Actor::Agent { person, scopes, .. } = office.whose(&field(&tokens, "access_token")) else {
        panic!("no program");
    };
    assert_eq!(person, id(ANA));
    assert_eq!(scopes, [ApiScope::ReadStudio, ApiScope::Draft]);
    let grants: Grants = read(office.look::<ListGrants>(ANA));
    assert_eq!(grants.items[0].program, "Our assistant");
    assert_eq!(grants.items[0].last_used_at, Some(office.now));
}

#[test]
fn a_person_gives_only_what_was_asked_for() {
    let office = Office::open();
    let program = office.program();
    let form = |field: &str| vec![(field.to_owned(), FieldCode::WrongForm)];
    for scopes in [vec![], vec![ApiScope::ReadStudio, ApiScope::EditPeople]] {
        let more = AllowAgent {
            scopes,
            ..yes(&program)
        };
        assert_eq!(wrong(office.act(ANA, &more)), form("scopes"));
    }
    for days in [0, 366] {
        let long = AllowAgent {
            days,
            ..yes(&program)
        };
        assert_eq!(wrong(office.act(ANA, &long)), form("days"));
    }
}

#[test]
fn a_code_is_only_for_the_program_that_began() {
    let office = Office::open();
    let program = office.program();
    let code = office.code(ANA, &yes(&program));
    let good = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("client_id", program.as_str()),
        ("redirect_uri", BACK),
        ("code_verifier", VERIFIER),
    ];
    for (at, other, word) in [
        (0, "password", "unsupported_grant_type"),
        (1, "another-code", "invalid_grant"),
        (2, "apc_1", "invalid_grant"),
        (3, "https://assistant.example/other", "invalid_grant"),
        (
            4,
            "the-verifier-of-someone-who-only-saw-the-code",
            "invalid_grant",
        ),
    ] {
        let mut pairs = good;
        pairs[at].1 = other;
        let reply = office.oauth(&pairs);
        assert_eq!((reply.status, &reply.body["error"]), (400, &json!(word)));
    }
    let missing = office.oauth(&good[..4]);
    assert_eq!(missing.body["error"], json!("invalid_request"));
    assert_eq!(office.oauth(&good).status, 200);
}

#[test]
fn a_code_that_comes_twice_ends_it_all() {
    let office = Office::open();
    let program = office.program();
    let code = office.code(ANA, &yes(&program));
    let tokens = office.exchange(&program, &code);
    let again = office.exchange(&program, &code);
    assert_eq!(again.body["error"], json!("invalid_grant"));
    let access = field(&tokens, "access_token");
    assert_eq!(office.whose(&access), Actor::Visitor);
}

#[test]
fn a_code_waits_two_minutes() {
    let mut office = Office::open();
    let program = office.program();
    let code = office.code(ANA, &yes(&program));
    office.now += SignedDuration::from_mins(2);
    let late = office.exchange(&program, &code);
    assert_eq!(late.body["error"], json!("invalid_grant"));
}

#[test]
fn our_command_line_tool_needs_no_one_to_write_it_down() {
    let mut office = Office::open();
    let mut yes = yes(COMMAND_LINE);
    yes.asked.redirect_uri = "http://127.0.0.1:4711/back".to_owned();
    let seen = info(office.asks(ANA, &yes.asked));
    assert!(seen.is_built_in);
    assert_eq!(seen.returns_to, ReturnPlace::ThisComputer);
    // A second sign-in, where no browser is.
    office.code(ANA, &yes);
    yes.asked.redirect_uri = format!("{HERE}/oauth/code");
    let seen = info(office.asks(ANA, &yes.asked));
    assert_eq!(seen.returns_to, ReturnPlace::ShownCode);
    let code = office.code(ANA, &yes);
    office.now += SignedDuration::from_mins(9);
    let tokens = office.oauth(&[
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("client_id", COMMAND_LINE),
        ("redirect_uri", &yes.asked.redirect_uri),
        ("code_verifier", VERIFIER),
    ]);
    assert_eq!(tokens.status, 200, "{tokens:?}");
    assert!(field(&tokens, "person").starts_with("Ana"), "{tokens:?}");
    // Nobody wrote it down, so nobody can take it off a list.
    let programs: openmind_contract::agents::Programs = read(office.ask::<ListPrograms>(
        ANA,
        Sent {
            input: Input::Pairs(""),
            idempotency_key: None,
        },
    ));
    assert_eq!(programs.items, []);

    let late = office.code(ANA, &yes);
    office.now += SignedDuration::from_mins(10);
    let refused = office.oauth(&[
        ("grant_type", "authorization_code"),
        ("code", &late),
        ("client_id", COMMAND_LINE),
        ("redirect_uri", &yes.asked.redirect_uri),
        ("code_verifier", VERIFIER),
    ]);
    assert_eq!(refused.status, 400);

    yes.asked.redirect_uri = "https://thief.example/oauth/code".to_owned();
    let unknown = Some(ProblemCode::UnknownProgram);
    assert_eq!(super::code(office.asks(ANA, &yes.asked)), unknown);
}

#[test]
fn another_program_is_not_told_who_the_person_is() {
    let (_, tokens) = Office::open().connected(ANA);
    assert_eq!(field(&tokens, "person"), "");
}

#[test]
fn a_program_gets_its_next_token_for_as_long_as_the_person_said() {
    let mut office = Office::open();
    let (program, first) = office.connected(ANA);
    office.now += SignedDuration::from_hours(1);
    let access = field(&first, "access_token");
    assert_eq!(office.whose(&access), Actor::Visitor);
    let next = office.refresh(&program, &field(&first, "refresh_token"));
    let access = field(&next, "access_token");
    assert_ne!(office.whose(&access), Actor::Visitor);
    office.now += SignedDuration::from_hours(90 * 24);
    let late = office.refresh(&program, &field(&next, "refresh_token"));
    assert_eq!(late.body["error"], json!("invalid_grant"));
}

#[test]
fn a_refresh_token_can_be_sent_again_for_a_minute_and_later_ends_it_all() {
    let mut office = Office::open();
    let (program, first) = office.connected(ANA);
    let old = field(&first, "refresh_token");
    let next = office.refresh(&program, &old);
    office.now += SignedDuration::from_secs(59);
    let again = office.refresh(&program, &old);
    assert_eq!(
        field(&again, "refresh_token"),
        field(&next, "refresh_token")
    );
    office.now += SignedDuration::from_secs(1);
    let stolen = office.refresh(&program, &old);
    assert_eq!(stolen.body["error"], json!("invalid_grant"));
    let ended = office.refresh(&program, &field(&next, "refresh_token"));
    assert_eq!(ended.body["error"], json!("invalid_grant"));
}

#[test]
fn a_refresh_token_cannot_be_made_up() {
    let office = Office::open();
    let (program, first) = office.connected(ANA);
    let token = field(&first, "refresh_token");
    let guessed = token.replacen(".1.", ".0.", 1);
    let refused = office.refresh(&program, &guessed);
    assert_eq!(refused.body["error"], json!("invalid_grant"));
    // And whoever tries ends nothing.
    assert_eq!(office.refresh(&program, &token).status, 200);
}

#[test]
fn a_token_is_good_only_at_this_address() {
    let office = Office::open();
    let (_, tokens) = office.connected(ANA);
    let access = field(&tokens, "access_token");
    let at = (office.now, "https://another.example");
    let elsewhere = caller(&office.studio.store, Some(&access), at).unwrap();
    assert_eq!(elsewhere.actor, Actor::Visitor);
}

#[test]
fn a_program_loses_what_its_person_loses() {
    let office = Office::open();
    let (_, tokens) = office.connected(ANA);
    let access = field(&tokens, "access_token");
    office.studio.script("DELETE FROM role_grants");
    let Actor::Agent { roles, .. } = office.whose(&access) else {
        panic!("no program");
    };
    assert_eq!(roles, []);
    office.studio.script("UPDATE people SET state = 'archived'");
    assert_eq!(office.whose(&access), Actor::Visitor);
}

#[test]
fn a_person_stops_their_own_programs_and_the_owner_all() {
    let office = Office::open();
    let program = office.program();
    let only_public = |person| {
        let asks = AllowAgent {
            asked: GetAccessAsked {
                scope: None,
                ..asked(&program)
            },
            scopes: vec![ApiScope::ReadPublic],
            days: 1,
        };
        let code = office.code(person, &asks);
        field(&office.exchange(&program, &code), "access_token")
    };
    let (anas, bos) = (only_public(ANA), only_public(BO));
    let seen = |person| read::<Grants>(office.look::<ListGrants>(person)).items;
    assert_eq!((seen(ANA).len(), seen(BO).len()), (2, 1));
    let of_ana = seen(ANA).into_iter().find(|it| it.person_id == id(ANA));
    let end = EndGrant {
        api_grant_id: of_ana.unwrap().api_grant_id,
    };
    let not_theirs = code(office.act(BO, &end));
    assert_eq!(not_theirs, Some(ProblemCode::NotFound));
    let everyone = StopAgents { everyone: true };
    let not_allowed = code(office.act(BO, &everyone));
    assert_eq!(not_allowed, Some(ProblemCode::NotAllowed));
    assert!(office.act(BO, &StopAgents { everyone: false }).is_ok());
    assert_eq!(office.whose(&bos), Actor::Visitor);
    assert_ne!(office.whose(&anas), Actor::Visitor);
    assert!(office.act(ANA, &everyone).is_ok());
    assert_eq!(office.whose(&anas), Actor::Visitor);
}

#[test]
fn stopping_all_and_a_new_password_also_end_what_has_only_just_been_allowed() {
    let ways: [fn(&Office) -> Outcome; 2] = [
        |office| office.act(ANA, &StopAgents { everyone: false }),
        |office| office.act(ANA, &SetPassword::example()),
    ];
    for end in ways {
        let office = Office::open();
        let (program, tokens) = office.connected(ANA);
        let code = office.code(ANA, &yes(&program));
        assert!(end(&office).is_ok());
        assert_eq!(office.exchange(&program, &code).status, 400);
        let access = field(&tokens, "access_token");
        assert_eq!(office.whose(&access), Actor::Visitor);
    }
}

/// One that was let in before may have been let in by someone else.
#[test]
fn a_first_second_factor_and_staff_who_sign_someone_out_stop_their_programs() {
    let office = Office::open();
    let adds_app = |office: &Office| {
        let app: AuthenticatorStarted = read(office.act(BO, &StartAuthenticator {}));
        let code = openmind_core::totp::shown(&app.secret.0, office.now).unwrap();
        office.act(BO, &ConfirmAuthenticator { code: code.into() })
    };
    let signs_out = |office: &Office| office.act(ANA, &SignOutPerson { person_id: id(BO) });
    let resets = |office: &Office| {
        office.act(
            ANA,
            &ResetSecondFactor {
                person_id: id(BO),
                email: None,
            },
        )
    };
    let ways: [fn(&Office) -> Outcome; 3] = [adds_app, signs_out, resets];
    for (number, way) in ways.into_iter().enumerate() {
        let program = office.program();
        let code = office.code(BO, &yes_of_client(&program));
        let tokens = office.exchange(&program, &code);
        let waiting = office.code(BO, &yes_of_client(&program));
        let token = field(&tokens, "access_token");
        assert!(matches!(office.whose(&token), Actor::Agent { .. }));
        assert!(way(&office).is_ok(), "{number}");
        assert_eq!(office.whose(&token), Actor::Visitor, "{number}");
        let next = field(&tokens, "refresh_token");
        assert_eq!(office.refresh(&program, &next).status, 400, "{number}");
        assert_eq!(office.exchange(&program, &waiting).status, 400, "{number}");
    }
}

fn yes_of_client(program: &str) -> AllowAgent {
    let mut yes = yes(program);
    yes.asked.scope = Some("book_for_me".to_owned());
    yes.scopes = vec![ApiScope::BookForMe];
    yes
}

#[test]
fn letting_a_program_in_takes_all_factors_and_is_told() {
    let office = Office::open();
    let program = office.program();
    let told = "SELECT count(*) AS n FROM effects WHERE effect_json LIKE '%program_allowed%'";
    let Actor::Person { id, roles, .. } = office.person(ANA) else {
        panic!("no person");
    };
    let actor = Actor::Person {
        id,
        roles,
        held_back: Vec::new(),
        strength: Strength::Fresh,
    };
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(&actor)
    };
    let sent = Sent {
        input: Input::Json(&serde_json::to_string(&yes(&program)).unwrap()),
        idempotency_key: Some("one-press-of-the-button"),
    };
    let refused = execute::<AllowAgent>(&office.studio.store, &ask, sent);
    assert_eq!(code(refused), Some(ProblemCode::NeedsStrongSignIn));
    assert_eq!(office.studio.count(told), 0);
    office.code(ANA, &yes(&program));
    assert_eq!(office.studio.count(told), 1);
    assert!(office.act(ANA, &CreateApiKey::example()).is_ok());
    assert_eq!(office.studio.count(told), 2);
}

#[test]
fn a_program_can_give_its_token_back() {
    for name in ["access_token", "refresh_token"] {
        let office = Office::open();
        let (_, tokens) = office.connected(ANA);
        let ask = office.studio.ask(&Actor::Visitor);
        let ask = Ask {
            now: office.now,
            ..ask
        };
        for token in ["unknown", &field(&tokens, name)] {
            let form = form(&[("token", token)]);
            let reply = take_back(&office.studio.store, &ask, &form).unwrap();
            assert_eq!(reply.status, 200);
        }
        let access = field(&tokens, "access_token");
        assert_eq!(office.whose(&access), Actor::Visitor);
    }
}

#[test]
fn a_server_gets_a_key_that_is_shown_once() {
    let mut office = Office::open();
    let refused = code(office.act(BO, &CreateApiKey::example()));
    assert_eq!(refused, Some(ProblemCode::NotAllowed));
    let made: ApiKeyMade = read(office.act(ANA, &CreateApiKey::example()));
    let key = made.key.0.reveal();
    assert!(matches!(office.whose(key), Actor::Agent { .. }));
    let stored = "SELECT count(*) AS n FROM command_receipts WHERE answer_json LIKE '%omk.%'";
    assert_eq!(office.studio.count(stored), 0);
    let grants: Grants = read(office.look::<ListGrants>(ANA));
    assert!(grants.items[0].is_key);
    office.now += SignedDuration::from_hours(365 * 24);
    assert_eq!(office.whose(key), Actor::Visitor);
}

/// A program that describes itself, as `person` meets it.
fn meet(office: &Office, actor: &Actor, site: &Site) -> Result<Option<Said>, Failed> {
    let ask = office.studio.ask(actor);
    let input = form(&[("client_id", SELF), ("redirect_uri", BACK)]);
    let services = Services {
        sign_in: site,
        programs: site,
        accounts: &no_cards(),
        apps: &no_apps(),
        old_systems: &no_old_systems(),
        texting: &Phones::default(),
        videos: &VideoShelf::default(),
        rooms: &LiveHouse::default(),
        robots: &MadeUpRobots,
    };
    let path = GetAccessAsked::FACTS.path;
    let said = before(services, &office.studio.store, &ask, (path, &input));
    said.now_or_never().unwrap()
}

#[test]
fn a_program_that_describes_itself_needs_no_one_to_write_it_down() {
    let office = Office::open();
    let ana = owner(ANA);
    let said = meet(&office, &ana, &Site(Ok(helper()))).unwrap();
    let ask = Ask {
        outside: said.as_ref(),
        now: office.now,
        ..office.studio.ask(&ana)
    };
    let input = serde_json::to_string(&yes(SELF)).unwrap();
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: Some(KEY),
    };
    let allowed: AgentAllowed = read(execute::<AllowAgent>(&office.studio.store, &ask, sent));
    let code = &after_the_mark(allowed.address.0.reveal())["code"];
    assert_eq!(office.exchange(SELF, code).status, 200);
    let grants: Grants = read(office.look::<ListGrants>(ANA));
    assert_eq!(grants.items[0].program, "Helper");
    // It is no program of the company, so it is not among those written down.
    let listed = body(office.look::<ListPrograms>(ANA)).unwrap();
    assert_eq!(listed, r#"{"items":[]}"#);
}

#[test]
fn a_description_must_be_that_of_its_own_address() {
    let office = Office::open();
    let ana = owner(ANA);
    let another = Program {
        id: "https://another.example/client.json".to_owned(),
        ..helper()
    };
    for (site, expected) in [
        (Site(Ok(another)), ProblemCode::UnknownProgram),
        (Site(Err(FaultKind::NotFound)), ProblemCode::UnknownProgram),
        (Site(Err(FaultKind::Down)), ProblemCode::ServiceUnavailable),
    ] {
        assert_eq!(code(meet(&office, &ana, &site)), Some(expected));
    }
}

#[test]
fn a_stranger_cannot_make_us_call_an_address() {
    let office = Office::open();
    let site = Site(Err(FaultKind::Down));
    assert_eq!(meet(&office, &Actor::Visitor, &site), Ok(None));
}

fn add_second_factor(office: &Office, person: u8) {
    let app: AuthenticatorStarted = read(office.act(person, &StartAuthenticator {}));
    let code = totp::shown(&app.secret.0, office.now).unwrap();
    let done: openmind_contract::sign_in::RecoveryCodes =
        read(office.act(person, &ConfirmAuthenticator { code: code.into() }));
    assert!(done.codes.len() <= 10);
}

fn list_staff_as(office: &Office, actor: &Actor) -> Option<ProblemCode> {
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(actor)
    };
    let input = serde_json::to_string(&ListStaff { studio_id: id(1) }).unwrap();
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: None,
    };
    code(answer::<ListStaff>(&office.studio.store, &ask, sent))
}

#[test]
fn a_program_gets_nothing_of_a_role_until_its_person_shows_two_factors() {
    let office = Office::open();
    let (_, tokens) = office.connected(ANA);
    let access = field(&tokens, "access_token");
    let actor = office.whose(&access);
    assert_eq!(
        list_staff_as(&office, &actor),
        Some(ProblemCode::NeedsSecondFactor)
    );

    // The first second factor stops the programs let in before.
    add_second_factor(&office, ANA);
    assert_eq!(office.whose(&access), Actor::Visitor);

    let (_, tokens) = office.connected(ANA);
    let access = field(&tokens, "access_token");
    let actor = office.whose(&access);
    assert_eq!(list_staff_as(&office, &actor), None);

    // Another second factor leaves them running.
    add_second_factor(&office, ANA);
    let actor = office.whose(&access);
    assert_eq!(list_staff_as(&office, &actor), None);
}

fn run_as<C: Command>(office: &Office, actor: &Actor, command: &C, key: &str) -> Outcome {
    let sent = Sent {
        input: Input::Json(&serde_json::to_string(command).unwrap()),
        idempotency_key: Some(key),
    };
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(actor)
    };
    execute::<C>(&office.studio.store, &ask, sent)
}

fn read_as<Q: Query>(office: &Office, actor: &Actor, input: &str) -> Outcome {
    let sent = Sent {
        input: Input::Json(input),
        idempotency_key: None,
    };
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(actor)
    };
    answer::<Q>(&office.studio.store, &ask, sent)
}

fn get_my_pay_as(office: &Office, actor: &Actor) -> Option<ProblemCode> {
    code(read_as::<GetMyPay>(office, actor, "{}"))
}

fn connects_for_money(office: &Office) -> (String, Reply) {
    let program = office.program();
    let requested = GetAccessAsked {
        scope: Some("read_money".to_owned()),
        ..asked(&program)
    };
    let yes = AllowAgent {
        asked: requested,
        scopes: vec![ApiScope::ReadMoney],
        days: 90,
    };
    let code = office.code(ANA, &yes);
    let tokens = office.exchange(&program, &code);
    assert_eq!(tokens.status, 200, "{tokens:?}");
    let access = field(&tokens, "access_token");
    (access, tokens)
}

fn held_back_person() -> Actor {
    Actor::Person {
        id: id(ANA),
        roles: vec![],
        held_back: owns_all(),
        strength: Strength::Strong,
    }
}

fn client_person() -> Actor {
    Actor::Person {
        id: id(BO),
        roles: vec![],
        held_back: vec![],
        strength: Strength::Strong,
    }
}

#[test]
fn a_held_back_person_cannot_say_yes_to_a_program() {
    let office = Office::open();
    let program = office.program();
    let (held, client) = (held_back_person(), client_person());
    let input = serde_json::to_string(&asked(&program)).unwrap();
    assert_eq!(
        code(read_as::<GetAccessAsked>(&office, &held, &input)),
        Some(ProblemCode::NeedsSecondFactor)
    );
    assert_eq!(
        code(read_as::<GetAccessAsked>(&office, &client, &input)),
        None
    );
    let for_client = AllowAgent {
        asked: GetAccessAsked {
            scope: Some("read_public".to_owned()),
            ..asked(&program)
        },
        scopes: vec![ApiScope::ReadPublic],
        days: 90,
    };
    assert_eq!(
        code(run_as(&office, &held, &for_client, "key-held-back-agent")),
        Some(ProblemCode::NeedsSecondFactor)
    );
    assert_eq!(
        code(run_as(&office, &client, &for_client, "key-client-agent")),
        None
    );
}

#[test]
fn a_held_back_person_cannot_make_an_api_key() {
    let office = Office::open();
    let (held, client) = (held_back_person(), client_person());
    assert_eq!(
        code(run_as(
            &office,
            &held,
            &CreateApiKey::example(),
            "key-held-back-key-0001"
        )),
        Some(ProblemCode::NeedsSecondFactor)
    );
    assert_eq!(
        code(run_as(
            &office,
            &client,
            &CreateApiKey::example(),
            "key-client-key-0001"
        )),
        Some(ProblemCode::NotAllowed)
    );
}

#[test]
fn a_grant_for_money_needs_its_person_to_have_two_factors() {
    let office = Office::open();
    let (access, _) = connects_for_money(&office);
    let actor = office.whose(&access);
    assert_eq!(
        get_my_pay_as(&office, &actor),
        Some(ProblemCode::NeedsSecondFactor)
    );

    add_second_factor(&office, ANA);
    let (access, _) = connects_for_money(&office);
    let actor = office.whose(&access);
    assert_eq!(get_my_pay_as(&office, &actor), None);

    office.studio.script("DELETE FROM authenticators");
    let actor = office.whose(&access);
    assert_eq!(
        get_my_pay_as(&office, &actor),
        Some(ProblemCode::NeedsSecondFactor)
    );
}

#[test]
fn a_program_learns_how_to_sign_in() {
    let about: Value = about_server(HERE);
    assert_eq!(about["issuer"], json!(HERE));
    assert_eq!(about["code_challenge_methods_supported"], json!(["S256"]));
    let scopes = about["scopes_supported"].as_array().unwrap();
    assert!(scopes.contains(&json!("read_public")));
}
