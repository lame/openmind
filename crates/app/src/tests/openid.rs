//! Signing in on a website with its own server, by the standard way, and what could go wrong there.

use base64::{
    Engine as _, engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD,
};
use openmind_contract::accounts::BlockSignIn;
use openmind_contract::openid::{
    AllowOpenId, GetOpenIdAsked, GetOpenIdSignOut, OpenIdAllowed, OpenIdAsked, OpenIdQuestion,
    OpenIdSignOut,
};
use openmind_core::keys::RootKey;
use openmind_core::outside::code_challenge;
use openmind_core::site_key::{KeyFacts, site_key};
use openmind_ports::ambient::Clock;
use serde_json::{Value, json};

use super::on_site::open;
use super::second_factor::read;
use super::sign_in::Desk;
use super::*;
use crate::sign_in::on_site::{FromPage, GetSiteVisitor, caller_from};
use crate::sign_in::openid::server::{NoInfo, Sent as Posted, give_token, take_back, user_info};

const SITE: &str = "sit_00000000010000000000000000";
const BACK: &str = "https://www.example.com/auth/back";
const VERIFIER: &str = "a-verifier-that-only-the-server-of-the-website-knows";

/// The server of a website, with the key that the studio gave it.
struct Website {
    desk: Desk,
    key: String,
}

fn key_of(root: &RootKey, number: u8, site: u8, ends_at: Timestamp) -> String {
    let facts = KeyFacts {
        id: id(number),
        site: id(site),
        ends_at,
    };
    site_key(root, &facts).reveal().to_owned()
}

impl Website {
    fn open() -> Self {
        let desk = open();
        let ends_at: Timestamp = "2028-01-05T14:00:00Z".parse().unwrap();
        desk.studio.script(
            r#"UPDATE sites SET returns_json =
                 '["https://www.example.com/auth/back","https://elsewhere.example/back"]'
               WHERE site_id = 'sit_00000000010000000000000000';
               INSERT INTO site_keys (site_key_id, site_id, name, created_at, expires_at) VALUES
                 ('sik_00000000010000000000000000', 'sit_00000000010000000000000000', 'Our server', 0, 1830693600000),
                 ('sik_00000000020000000000000000', 'sit_00000000020000000000000000', 'Other', 0, 1830693600000);"#,
        );
        let key = key_of(&desk.studio.secrets.root, 1, 1, ends_at);
        Self { desk, key }
    }

    fn asks(&self, session: &str, asked: &GetOpenIdAsked) -> Result<OpenIdAsked, Failed> {
        let pairs = serde_urlencoded::to_string(asked).unwrap();
        let sent = Sent {
            input: Input::Pairs(&pairs),
            idempotency_key: None,
        };
        let session = Some(session).filter(|session| !session.is_empty());
        let answer = self.desk.with(session, |ask| {
            answer::<GetOpenIdAsked>(&self.desk.studio.store, ask, sent)
        })?;
        Ok(serde_json::from_str(&answer.body).unwrap())
    }

    fn question(&self, session: &str, asked: &GetOpenIdAsked) -> OpenIdQuestion {
        match self.asks(session, asked).unwrap() {
            OpenIdAsked::Ask(question) => question,
            OpenIdAsked::GoBack { address } => panic!("sent to {}", address.0.reveal()),
        }
    }

    /// The word of the standard with which the website gets the person back.
    fn turned_away(&self, session: &str, asked: &GetOpenIdAsked) -> String {
        match self.asks(session, asked).unwrap() {
            OpenIdAsked::Ask(_) => String::new(),
            OpenIdAsked::GoBack { address } => {
                let address = address.0.reveal();
                assert!(address.starts_with(&format!("{BACK}?")), "{address}");
                in_address(address, "error")
            }
        }
    }

    fn allows(&self, session: &str, asked: &GetOpenIdAsked) -> Result<String, Failed> {
        let allow = AllowOpenId {
            asked: asked.clone(),
        };
        let answer = self.desk.act(Some(session), &allow)?;
        let allowed: OpenIdAllowed = serde_json::from_str(&answer.body).unwrap();
        Ok(allowed.address.0.reveal().to_owned())
    }

    fn code(&self, session: &str, asked: &GetOpenIdAsked) -> String {
        in_address(&self.allows(session, asked).unwrap(), "code")
    }

    /// What the server of the website sends us, and what it hears.
    fn posts(&self, pairs: &[(&str, &str)]) -> (u16, Value) {
        let mut pairs = pairs.to_vec();
        pairs.extend([("client_id", SITE), ("client_secret", self.key.as_str())]);
        let form = serde_urlencoded::to_string(pairs).unwrap();
        self.sends(Posted {
            authorization: None,
            form: &form,
        })
    }

    fn sends(&self, sent: Posted<'_>) -> (u16, Value) {
        let store = &self.desk.studio.store;
        let reply = self.desk.with(None, |ask| give_token(store, ask, sent));
        let reply = reply.unwrap();
        (reply.status, reply.body)
    }

    fn brings(&self, code: &str) -> (u16, Value) {
        self.posts(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", BACK),
            ("code_verifier", VERIFIER),
        ])
    }

    fn renews(&self, refresh: &str) -> (u16, Value) {
        self.posts(&[("grant_type", "refresh_token"), ("refresh_token", refresh)])
    }

    /// From the button to the tokens.
    fn signs_in(&self, session: &str, scope: &str) -> Value {
        let code = self.code(session, &asked(scope));
        let (status, tokens) = self.brings(&code);
        assert_eq!(status, 200, "{tokens}");
        tokens
    }

    fn info(&self, token: &str) -> Result<Value, NoInfo> {
        let store = &self.desk.studio.store;
        self.desk
            .with(None, |ask| user_info(store, ask, token))
            .unwrap()
    }

    /// Whether the token opens the rest of our API at this address of the website.
    fn opens(&self, token: &str, origin: &str) -> bool {
        let studio = &self.desk.studio;
        let from = FromPage {
            origin,
            token: Some(token),
            is_server: true,
            cookies: &[],
        };
        let now = self.desk.clock.now();
        let who = caller_from(&studio.store, from, &studio.secrets.root, now).unwrap();
        let ask = Ask {
            now,
            page: who.page.as_ref(),
            ..studio.ask(&who.actor)
        };
        answer::<GetSiteVisitor>(&studio.store, &ask, NOTHING).is_ok()
    }
}

fn asked(scope: &str) -> GetOpenIdAsked {
    GetOpenIdAsked {
        client_id: SITE.to_owned(),
        redirect_uri: BACK.to_owned(),
        scope: Some(scope.to_owned()),
        state: Some("a state & more".to_owned()),
        nonce: Some("n-1".to_owned()),
        code_challenge: Some(code_challenge(VERIFIER)),
        ..GetOpenIdAsked::example()
    }
}

fn in_address(address: &str, name: &str) -> String {
    let (_, query) = address.split_once('?').unwrap();
    let pairs: Vec<(String, String)> = serde_urlencoded::from_str(query).unwrap();
    let found = pairs.into_iter().find(|(own, _)| own == name);
    found.map(|(_, value)| value).unwrap_or_default()
}

fn text(value: &Value, name: &str) -> String {
    let text = value.get(name).and_then(Value::as_str);
    text.unwrap_or_default().to_owned()
}

fn claims(tokens: &Value) -> Value {
    let token = text(tokens, "id_token");
    let part = token.split('.').nth(1).unwrap();
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).unwrap()).unwrap()
}

fn error(reply: &(u16, Value)) -> (u16, String) {
    (reply.0, text(&reply.1, "error"))
}

#[test]
fn a_person_reads_who_asks_before_they_say_yes() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let asked = asked("openid email profile address");
    let question = website.question(&bea, &asked);
    assert_eq!(
        (question.name.as_str(), question.host.as_str()),
        ("Our website", "www.example.com")
    );
    assert_eq!(question.scopes.len(), 3);
    assert!(!question.sign_in_again);
    let no = question.refuse.0.reveal();
    assert_eq!(in_address(no, "error"), "access_denied");
    let address = website.allows(&bea, &asked).unwrap();
    assert!(address.starts_with(BACK), "{address}");
    assert_eq!(in_address(&address, "state"), "a state & more");
    assert_eq!(in_address(&address, "iss"), "https://studio.example/oidc");
}

#[test]
fn a_website_learns_who_signed_in() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    website.desk.studio.script(
        "UPDATE people SET given_name = 'Bea', family_name = 'Lee', locale = 'es'
         WHERE given_name = ''",
    );
    let tokens = website.signs_in(&bea, "openid email profile address");
    assert_eq!(text(&tokens, "scope"), "openid email profile");
    assert_eq!(tokens.get("refresh_token"), None);
    let who = website.desk.me(&bea).unwrap().person_id;
    let now = website.desk.clock.now().as_second();
    assert_eq!(
        claims(&tokens),
        json!({
            "iss": "https://studio.example/oidc",
            "aud": SITE,
            "sub": who,
            "iat": now,
            "exp": now + 3_600,
            "auth_time": now,
            "nonce": "n-1",
            "email": "bea@example.com",
            "email_verified": true,
            "name": "Bea Lee",
            "given_name": "Bea",
            "family_name": "Lee",
            "locale": "es",
        })
    );
    let info = website.info(&text(&tokens, "access_token")).unwrap();
    assert_eq!(text(&info, "email"), "bea@example.com");
    assert_eq!(info.get("nonce"), None);
}

#[test]
fn a_website_gets_what_a_page_of_it_would_have() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let access = text(&website.signs_in(&bea, "openid"), "access_token");
    assert!(website.opens(&access, "https://www.example.com"));
    assert!(!website.opens(&access, "https://www.studio.example"));
    // And never our own pages.
    assert!(website.desk.me(&access).is_err());
}

#[test]
fn it_is_told_only_what_it_asked_for() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let tokens = website.signs_in(&bea, "openid");
    assert_eq!(claims(&tokens).get("email"), None);
    let info = website.info(&text(&tokens, "access_token")).unwrap();
    assert_eq!(info.as_object().unwrap().len(), 1);
}

#[test]
fn a_code_works_once_and_a_second_try_ends_what_it_began() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let code = website.code(&bea, &asked("openid"));
    let (_, tokens) = website.brings(&code);
    let access = text(&tokens, "access_token");
    assert!(website.info(&access).is_ok());
    assert_eq!(error(&website.brings(&code)), (400, "invalid_grant".into()));
    assert_eq!(website.info(&access), Err(NoInfo::InvalidToken));

    let late = website.code(&bea, &asked("openid"));
    website.desk.pass(2);
    assert_eq!(error(&website.brings(&late)), (400, "invalid_grant".into()));
}

#[test]
fn a_code_is_only_for_the_one_who_asked_for_it() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let code = website.code(&bea, &asked("openid"));
    let usual = [
        ("grant_type", "authorization_code"),
        ("code", code.as_str()),
        ("redirect_uri", BACK),
        ("code_verifier", VERIFIER),
    ];
    let other = "another-verifier-of-the-same-length-as-the-first-one";
    for (place, value) in [
        (2, ("redirect_uri", "https://elsewhere.example/back")),
        (3, ("code_verifier", other)),
        (3, ("unknown", "")),
        (2, ("unknown", "")),
    ] {
        let mut pairs = usual;
        pairs[place] = value;
        let reply = website.posts(&pairs);
        assert_eq!(error(&reply), (400, "invalid_grant".into()), "{value:?}");
    }
    // Another website of the same studio can't use it either, and spends nothing.
    let ends_at = "2028-01-05T14:00:00Z".parse().unwrap();
    let root = &website.desk.studio.secrets.root;
    let theirs = Website {
        key: key_of(root, 2, 2, ends_at),
        desk: open(),
    };
    let mut pairs = usual.to_vec();
    let second = "sit_00000000020000000000000000";
    pairs.extend([("client_id", second), ("client_secret", &theirs.key)]);
    let form = serde_urlencoded::to_string(pairs).unwrap();
    let reply = website.sends(Posted {
        authorization: None,
        form: &form,
    });
    assert_eq!(error(&reply), (400, "invalid_grant".into()));
    assert_eq!(website.brings(&code).0, 200);
}

#[test]
fn a_server_shows_its_key_in_either_of_two_ways() {
    let website = Website::open();
    let form = "grant_type=refresh_token&refresh_token=x";
    let basic = |id: &str, key: &str| format!("Basic {}", STANDARD.encode(format!("{id}:{key}")));
    let good = basic(SITE, &website.key);
    let tries = [
        // Known, and then only the token is wrong.
        (Some(good.clone()), form.to_owned(), 400),
        (None, form.to_owned(), 401),
        (Some("Bearer x".to_owned()), form.to_owned(), 401),
        (Some(basic(SITE, "osk.x")), form.to_owned(), 401),
        (
            Some(basic("sit_00000000020000000000000000", &website.key)),
            form.to_owned(),
            401,
        ),
        // Both at once is not allowed, nor two names.
        (Some(good.clone()), format!("{form}&client_secret=y"), 401),
        (Some(good), format!("{form}&client_id=y"), 401),
    ];
    for (authorization, form, expected) in tries {
        let (status, body) = website.sends(Posted {
            authorization: authorization.as_deref(),
            form: &form,
        });
        assert_eq!(status, expected, "{authorization:?} {body}");
    }
    let ended = "UPDATE site_keys SET ended_at = 1";
    website.desk.studio.script(ended);
    assert_eq!(error(&website.renews("x")), (401, "invalid_client".into()));
}

#[test]
fn a_person_is_sent_only_to_an_address_that_the_studio_wrote_down() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    for address in [
        "https://www.example.com/auth/other",
        "https://www.example.com/auth/back/",
        "https://www.example.com/auth/back?a=b",
        "https://www.studio.example/auth/back",
        // Listed, but at no address of the website itself.
        "https://elsewhere.example/back",
        "javascript:alert(1)",
        "",
    ] {
        let asked = GetOpenIdAsked {
            redirect_uri: address.to_owned(),
            ..asked("openid")
        };
        let refusal = code(website.asks(&bea, &asked));
        assert_eq!(refusal, Some(ProblemCode::OriginNotListed), "{address}");
        let refusal = code(website.allows(&bea, &asked));
        assert_eq!(refusal, Some(ProblemCode::OriginNotListed), "{address}");
    }
    let unknown = GetOpenIdAsked {
        client_id: "sit_00000000990000000000000000".to_owned(),
        ..asked("openid")
    };
    assert_eq!(
        code(website.asks(&bea, &unknown)),
        Some(ProblemCode::OriginNotListed)
    );
    website
        .desk
        .studio
        .script(r#"UPDATE sites SET allows_json = '{"sign_in":false,"payment":false}'"#);
    let refusal = code(website.asks(&bea, &asked("openid")));
    assert_eq!(refusal, Some(ProblemCode::TurnedOffHere));
}

type Change<'a> = &'a dyn Fn(&mut GetOpenIdAsked);

#[test]
fn a_website_hears_what_was_wrong_with_its_request() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let some = |text: &str| Some(text.to_owned());
    let tries: [(&str, Change<'_>); 9] = [
        ("", &|_| ()),
        ("unsupported_response_type", &|asked| {
            asked.response_type = some("token");
        }),
        ("invalid_scope", &|asked| asked.scope = some("email")),
        ("invalid_request", &|asked| {
            asked.response_mode = some("fragment");
        }),
        ("invalid_request", &|asked| {
            asked.code_challenge_method = some("plain");
        }),
        ("invalid_request", &|asked| asked.max_age = some("soon")),
        // One of the two ties the answer to the browser that asked.
        ("", &|asked| asked.nonce = None),
        ("", &|asked| {
            asked.code_challenge = None;
            asked.code_challenge_method = None;
        }),
        ("invalid_request", &|asked| {
            asked.nonce = None;
            asked.code_challenge = None;
            asked.code_challenge_method = None;
        }),
    ];
    for (expected, change) in tries {
        let mut asked = asked("openid");
        change(&mut asked);
        assert_eq!(website.turned_away(&bea, &asked), expected, "{asked:?}");
        let allowed = website.allows(&bea, &asked);
        assert_eq!(allowed.is_ok(), expected.is_empty(), "{asked:?}");
    }
}

#[test]
fn without_a_challenge_nobody_brings_a_verifier() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let asked = GetOpenIdAsked {
        code_challenge: None,
        code_challenge_method: None,
        ..asked("openid")
    };
    let code = website.code(&bea, &asked);
    assert_eq!(error(&website.brings(&code)), (400, "invalid_grant".into()));
    let reply = website.posts(&[
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", BACK),
    ]);
    assert_eq!(reply.0, 200);
}

#[test]
fn nobody_is_told_to_a_website_without_being_asked() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let silent = GetOpenIdAsked {
        prompt: Some("none".to_owned()),
        ..asked("openid")
    };
    assert_eq!(website.turned_away(&bea, &silent), "interaction_required");
    assert_eq!(website.turned_away("", &silent), "login_required");
    let visitor = website.question("", &asked("openid"));
    assert!(!visitor.sign_in_again);
}

#[test]
fn a_website_can_ask_who_is_there_now() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let then = website.desk.clock.now().as_second();
    website.desk.pass(6);
    let again = GetOpenIdAsked {
        prompt: Some("login".to_owned()),
        ..asked("openid")
    };
    assert!(website.question(&bea, &again).sign_in_again);
    let refusal = code(website.allows(&bea, &again));
    assert_eq!(refusal, Some(ProblemCode::NeedsFreshSignIn));
    let newer = website.desk.sign_in("bea@example.com");
    assert!(!website.question(&newer, &again).sign_in_again);
    // Otherwise it hears how long ago it was.
    let tokens = website.signs_in(&bea, "openid");
    assert_eq!(claims(&tokens).get("auth_time"), Some(&json!(then)));
}

#[test]
fn a_server_stays_signed_in_and_a_stolen_token_ends_it() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let tokens = website.signs_in(&bea, "openid offline_access");
    let first = text(&tokens, "refresh_token");
    website.desk.pass(61);
    let access = text(&tokens, "access_token");
    assert_eq!(website.info(&access), Err(NoInfo::InvalidToken));

    let (status, next) = website.renews(&first);
    assert_eq!(claims(&next).get("nonce"), None);
    assert_eq!(status, 200, "{next}");
    assert!(website.info(&text(&next, "access_token")).is_ok());
    // An answer that got lost can be had once more for a minute.
    let (_, same) = website.renews(&first);
    assert_eq!(text(&same, "refresh_token"), text(&next, "refresh_token"));
    website.desk.pass(29 * 24 * 60);
    let (status, last) = website.renews(&text(&next, "refresh_token"));
    assert_eq!(status, 200, "{last}");

    assert_eq!(
        error(&website.renews(&first)),
        (400, "invalid_grant".into())
    );
    let gone = website.renews(&text(&last, "refresh_token"));
    assert_eq!(error(&gone), (400, "invalid_grant".into()));
    assert_eq!(
        website.info(&text(&last, "access_token")),
        Err(NoInfo::InvalidToken)
    );
}

#[test]
fn a_page_cannot_read_an_address_with_its_own_token() {
    let website = Website::open();
    let session =
        "INSERT INTO site_sessions (site_session_id, site_id, person_id, origin, created_at,
        expires_at) SELECT 'sis_00000000090000000000000000', 'sit_00000000010000000000000000',
        person_id, 'https://www.example.com', 0, 2000000000000 FROM people LIMIT 1";
    website.desk.studio.script(session);
    let place = openmind_core::site_session::Place {
        session: &id(9),
        site: &id(1),
        origin: "https://www.example.com",
    };
    let ends_at = "2027-01-05T15:00:00Z".parse().unwrap();
    let root = &website.desk.studio.secrets.root;
    let token = openmind_core::site_session::token(root, place, ends_at);
    assert!(website.opens(token.reveal(), "https://www.example.com"));
    assert_eq!(website.info(token.reveal()), Err(NoInfo::InsufficientScope));
}

#[test]
fn whoever_is_kept_out_is_so_on_websites_too() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let tokens = website.signs_in(&bea, "openid offline_access");
    let waiting = website.code(&bea, &asked("openid"));
    let person_id = website.desk.me(&bea).unwrap().person_id;
    let block = BlockSignIn {
        person_id,
        reason: "Asked for it on the phone".to_owned(),
    };
    website.desk.studio.script(
        "INSERT OR IGNORE INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000070000000000000000', 'Cy', 'Fox', 'active', 0, 0)",
    );
    let staff = Actor::Person {
        id: id(7),
        roles: vec![RoleAt {
            role: HeldRole::Named(Role::Manager),
            at: Scope::Company,
        }],
        held_back: Vec::new(),
        strength: Strength::Fresh,
    };
    let sent = Sent {
        input: Input::Json(&serde_json::to_string(&block).unwrap()),
        idempotency_key: Some("one-press-of-the-button"),
    };
    let ask = Ask {
        now: website.desk.clock.now(),
        ..website.desk.studio.ask(&staff)
    };
    assert_eq!(
        code(execute::<BlockSignIn>(
            &website.desk.studio.store,
            &ask,
            sent
        )),
        None
    );

    assert_eq!(
        website.info(&text(&tokens, "access_token")),
        Err(NoInfo::InvalidToken)
    );
    let refresh = text(&tokens, "refresh_token");
    assert_eq!(
        error(&website.renews(&refresh)),
        (400, "invalid_grant".into())
    );
    assert_eq!(
        error(&website.brings(&waiting)),
        (400, "invalid_grant".into())
    );
    assert!(website.desk.me(&bea).is_err());
    let sent = website.desk.start("bea@example.com").unwrap();
    let typed = website.desk.code();
    let again = website
        .desk
        .finish(&sent, &typed, openmind_core::sign_in::Client::Web);
    assert_eq!(code(again), Some(ProblemCode::SignInBlocked));
}

#[test]
fn a_website_signs_someone_out_here() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let store = &website.desk.studio.store;
    let gives_back = |token: &str, key: &str| {
        let pairs = [
            ("token", token),
            ("client_id", SITE),
            ("client_secret", key),
        ];
        let form = serde_urlencoded::to_string(pairs).unwrap();
        let sent = Posted {
            authorization: None,
            form: &form,
        };
        let reply = website.desk.with(None, |ask| take_back(store, ask, sent));
        reply.unwrap().status
    };
    for name in ["access_token", "refresh_token"] {
        let tokens = website.signs_in(&bea, "openid offline_access");
        let access = text(&tokens, "access_token");
        assert_eq!(gives_back(&text(&tokens, name), "osk.x"), 401);
        assert!(website.info(&access).is_ok());
        assert_eq!(gives_back(&text(&tokens, name), &website.key), 200);
        assert_eq!(website.info(&access), Err(NoInfo::InvalidToken));
    }
    assert_eq!(gives_back("nothing", &website.key), 200);
}

#[test]
fn after_a_sign_out_people_go_back_only_to_a_listed_address() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    let hint = text(&website.signs_in(&bea, "openid"), "id_token");
    let asks = |pairs: &[(&str, &str)]| -> OpenIdSignOut {
        let pairs = serde_urlencoded::to_string(pairs).unwrap();
        let sent = Sent {
            input: Input::Pairs(&pairs),
            idempotency_key: None,
        };
        let store = &website.desk.studio.store;
        read(
            website
                .desk
                .with(None, |ask| answer::<GetOpenIdSignOut>(store, ask, sent)),
        )
    };
    let back = ("post_logout_redirect_uri", BACK);
    let found = asks(&[("id_token_hint", &hint), back, ("state", "s")]);
    assert_eq!(found.name.as_deref(), Some("Our website"));
    assert_eq!(found.address, Some(format!("{BACK}?state=s")));
    let by_id = asks(&[("client_id", SITE), back]);
    assert_eq!(by_id.address.as_deref(), Some(BACK));
    assert_eq!(asks(&[back]).address, None);
    let elsewhere = ("post_logout_redirect_uri", "https://bad.example/");
    assert_eq!(asks(&[("client_id", SITE), elsewhere]).address, None);
}

/// Whoever set the company up named the first owner's address, and nobody typed in a code from there.
#[test]
fn an_address_that_nobody_proved_is_said_to_be_so() {
    let website = Website::open();
    let bea = website.desk.sign_in("bea@example.com");
    website
        .desk
        .studio
        .script("UPDATE contact_points SET verified_at = NULL");
    let info = |tokens: &Value| website.info(&text(tokens, "access_token")).unwrap();
    let told = info(&website.signs_in(&bea, "openid email"));
    assert_eq!(told["email"], "bea@example.com");
    assert_eq!(told["email_verified"], false);
}
