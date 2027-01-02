//! Signing in on a website of the studio, and what a bad script there could try.

use openmind_contract::me::Sessions;
use openmind_contract::sign_in::{CodeSent, Token};
use openmind_contract::site_sessions::{
    AllowSiteSignIn, EndMySiteSession, EndSiteSession, FinishSiteSignIn, GetSiteSignInAsked,
    RenewSiteSession, SignedInOnSite, SiteHere, SiteSignIn, SiteSignInAllowed, SiteSignInAsked,
    SiteVisitor, StartSiteSignIn,
};
use openmind_contract::sites::{ChangeSite, RemoveSite, SiteAllows};
use openmind_core::sign_in::Client;
use openmind_ports::ambient::Clock;

use super::second_factor::read;
use super::sign_in::Desk;
use super::*;
use crate::action::{CalledFrom, SessionChange};
use crate::me::ListSessions;
use crate::sign_in::caller;
use crate::sign_in::on_site::{FromPage, GetSiteHere, GetSiteVisitor, caller_from};

/// Under the same name as the instance of the tests, which is <https://studio.example>.
const NEAR: &str = "https://www.studio.example";
const FAR: &str = "https://www.example.com";
/// Of another website of the same company.
const OTHER: &str = "https://other.example.com";
const SITE: &str = "sit_00000000010000000000000000";

/// A browser that shows one page of a website.
struct Tab<'a> {
    desk: &'a Desk,
    origin: &'static str,
    token: Option<String>,
    cookies: Vec<(String, String)>,
}

pub fn open() -> Desk {
    let desk = Desk::open();
    desk.studio.script(
        r#"INSERT INTO sites VALUES
             ('sit_00000000010000000000000000', NULL, 'Our website',
              '["https://www.studio.example","https://www.example.com"]', '[]',
              '{"sign_in":true,"payment":false}', 0, NULL, 1),
             ('sit_00000000020000000000000000', NULL, 'Workshops', '["https://other.example.com"]',
              '[]', '{"sign_in":true,"payment":true}', 0, NULL, 1);"#,
    );
    desk
}

impl<'a> Tab<'a> {
    fn at(desk: &'a Desk, origin: &'static str) -> Self {
        Self {
            desk,
            origin,
            token: None,
            cookies: Vec::new(),
        }
    }

    fn with<T>(&self, work: impl FnOnce(&Ask<'_>) -> T) -> T {
        let from = FromPage {
            origin: self.origin,
            token: self.token.as_deref(),
            is_server: false,
            cookies: &self.cookies,
        };
        let studio = &self.desk.studio;
        let now = self.desk.clock.now();
        let who = caller_from(&studio.store, from, &studio.secrets.root, now).unwrap();
        let ask = Ask {
            now,
            page: who.page.as_ref(),
            ..studio.ask(&who.actor)
        };
        work(&ask)
    }

    fn act<C: Command>(&self, command: &C) -> Outcome {
        let key = self.desk.studio.ids.next("a-key-of-one-press");
        let sent = Sent {
            input: Input::Json(&serde_json::to_string(command).unwrap()),
            idempotency_key: Some(&key),
        };
        self.with(|ask| execute::<C>(&self.desk.studio.store, ask, sent))
    }

    fn read<Q: Query>(&self) -> Outcome {
        self.with(|ask| answer::<Q>(&self.desk.studio.store, ask, NOTHING))
    }

    fn start(&self, email: &str) -> Result<CodeSent, Failed> {
        let start = StartSiteSignIn {
            email: email.into(),
            language: None,
        };
        let answer = self.act(&start)?;
        Ok(serde_json::from_str(&answer.body).unwrap())
    }

    /// Does with the cookies what a browser does.
    fn keep(&mut self, outcome: Outcome) -> Outcome {
        if let Ok(answer) = &outcome {
            match &answer.session {
                SessionChange::StartOnSite(kept) => {
                    let value = kept.value.reveal().to_owned();
                    self.cookies = vec![(kept.site.to_string(), value)];
                }
                SessionChange::EndOnSite(_) => self.cookies.clear(),
                SessionChange::None
                | SessionChange::Start(_)
                | SessionChange::StartDesk { .. }
                | SessionChange::End => {}
            }
        }
        outcome
    }

    fn finish(&mut self, command: &FinishSiteSignIn) -> Outcome {
        let outcome = self.act(command);
        self.keep(outcome)
    }

    fn sign_in(&mut self, email: &str) -> SignedInOnSite {
        let sent = self.start(email).unwrap();
        let code = self.desk.code();
        let done = signed_in(self.finish(&with_code(&sent, &code)));
        self.token = Some(done.token.0.reveal().to_owned());
        done
    }

    fn renew(&mut self) -> Result<SignedInOnSite, Failed> {
        let outcome = self.act(&RenewSiteSession {});
        let answer = self.keep(outcome)?;
        let done: SignedInOnSite = serde_json::from_str(&answer.body).unwrap();
        self.token = Some(done.token.0.reveal().to_owned());
        Ok(done)
    }

    fn who(&self) -> Result<SiteVisitor, Failed> {
        let answer = self.read::<GetSiteVisitor>()?;
        Ok(serde_json::from_str(&answer.body).unwrap())
    }

    fn is_in(&self) -> bool {
        self.who().is_ok()
    }
}

fn with_code(sent: &CodeSent, code: &str) -> FinishSiteSignIn {
    FinishSiteSignIn::Code {
        challenge_id: sent.challenge_id.clone(),
        code: code.into(),
    }
}

fn signed_in(outcome: Outcome) -> SignedInOnSite {
    match read(outcome) {
        SiteSignIn::SignedIn(done) => done,
        SiteSignIn::Continue { url } => panic!("sent to {url}"),
    }
}

#[test]
fn a_visitor_signs_in_without_leaving_the_website() {
    let desk = open();
    let mut tab = Tab::at(&desk, NEAR);
    assert_eq!(code(tab.who()), Some(ProblemCode::NeedsSignIn));
    let done = tab.sign_in("bea@example.com");
    assert!(done.new_here && done.renews);
    let text = desk.mail.sent.borrow().last().unwrap().text.clone();
    assert!(
        text.contains("Type it only at www.studio.example."),
        "{text}"
    );
    let name = openmind_contract::me::UpdateMe {
        given_name: "Bea".into(),
        family_name: "Lee".into(),
    };
    assert!(tab.act(&name).is_ok());
    let who = tab.who().unwrap();
    assert_eq!((who.given_name.as_str(), who.forms_to_sign), ("Bea", 0));
    desk.pass(61);
    assert!(!tab.is_in());

    // The same person as on our own pages.
    let own = desk.sign_in("bea@example.com");
    assert_eq!(desk.me(&own).unwrap().given_name, "Bea");
    let text = desk.mail.sent.borrow().last().unwrap().text.clone();
    assert!(text.contains("Type it only at studio.example."), "{text}");
}

#[test]
fn a_code_on_a_website_shows_as_well_that_emails_arrive() {
    let desk = open();
    let mut tab = Tab::at(&desk, NEAR);
    tab.sign_in("bea@example.com");
    desk.hears_that_it_came_back("bea@example.com", 0);
    assert_eq!(desk.returned(), 1);
    tab.sign_in("bea@example.com");
    assert_eq!(desk.returned(), 0);
}

#[test]
fn a_code_opens_only_where_it_was_asked_for() {
    let desk = open();
    let near = Tab::at(&desk, NEAR);
    let sent = near.start("bea@example.com").unwrap();
    let typed = desk.code();
    for elsewhere in [FAR, OTHER] {
        let outcome = Tab::at(&desk, elsewhere).act(&with_code(&sent, &typed));
        assert_eq!(code(outcome), Some(ProblemCode::CodeOver), "{elsewhere}");
    }
    let here = desk.finish(&sent, &typed, Client::Web);
    assert_eq!(code(here), Some(ProblemCode::CodeOver));
    let own = desk.start("bea@example.com").unwrap();
    let own_code = desk.code();
    let on_site = near.act(&with_code(&own, &own_code));
    assert_eq!(code(on_site), Some(ProblemCode::CodeOver));

    let wrong = near.act(&with_code(&sent, "0000 0000"));
    assert_eq!(code(wrong), Some(ProblemCode::WrongCode));
    assert!(near.act(&with_code(&sent, &typed)).is_ok());
    let again = near.act(&with_code(&sent, &typed));
    assert_eq!(code(again), Some(ProblemCode::CodeOver));
}

#[test]
fn nobody_fills_a_mailbox_or_guesses_for_long() {
    let desk = open();
    let tab = Tab::at(&desk, NEAR);
    let sent = tab.start("bea@example.com").unwrap();
    let typed = desk.code();
    for _ in 0..5 {
        let wrong = tab.act(&with_code(&sent, "0000 0000"));
        assert_eq!(code(wrong), Some(ProblemCode::WrongCode));
    }
    let right = tab.act(&with_code(&sent, &typed));
    assert_eq!(code(right), Some(ProblemCode::CodeOver));
    for _ in 0..4 {
        assert!(tab.start("bea@example.com").is_ok());
    }
    let other = Tab::at(&desk, OTHER);
    let sixth = other.start("bea@example.com");
    assert_eq!(code(sixth), Some(ProblemCode::TooManyRequests));
    assert!(other.start("cleo@example.com").is_ok());
    desk.pass(61);
    assert!(tab.start("bea@example.com").is_ok());
}

#[test]
fn a_browser_stays_signed_in_and_a_stolen_cookie_ends_it() {
    let desk = open();
    let mut tab = Tab::at(&desk, NEAR);
    tab.sign_in("bea@example.com");
    let first = tab.cookies.clone();
    desk.pass(61);
    assert!(tab.renew().is_ok() && tab.is_in());
    assert_ne!(tab.cookies, first);

    // A second tab sent the one before at the same moment.
    let mut second = Tab::at(&desk, NEAR);
    second.cookies.clone_from(&first);
    assert!(second.renew().is_ok() && second.is_in());
    assert_eq!(second.cookies, first);

    for days in [29, 29] {
        desk.pass(days * 24 * 60);
        assert!(tab.renew().is_ok());
    }
    let mut thief = Tab::at(&desk, NEAR);
    thief.cookies = first;
    assert_eq!(code(thief.renew()), Some(ProblemCode::NeedsSignIn));
    assert!(!tab.is_in());
    assert_eq!(code(tab.renew()), Some(ProblemCode::NeedsSignIn));
}

#[test]
fn who_stays_away_for_a_month_signs_in_again() {
    let desk = open();
    let mut tab = Tab::at(&desk, NEAR);
    tab.sign_in("bea@example.com");
    desk.pass(31 * 24 * 60);
    assert_eq!(code(tab.renew()), Some(ProblemCode::NeedsSignIn));
}

#[test]
fn far_from_our_address_the_sign_in_lasts_for_the_day() {
    let desk = open();
    let mut tab = Tab::at(&desk, FAR);
    let done = tab.sign_in("bea@example.com");
    assert!(!done.renews && tab.cookies.is_empty());
    desk.pass(12 * 60 - 1);
    assert!(tab.is_in());
    desk.pass(1);
    assert!(!tab.is_in());
    assert_eq!(code(tab.renew()), Some(ProblemCode::NeedsSignIn));
}

#[test]
fn a_cookie_counts_only_at_the_address_where_it_began() {
    let desk = open();
    desk.studio.script(
        r#"UPDATE sites SET origins_json =
             '["https://www.studio.example","https://m.studio.example"]'
           WHERE site_id = 'sit_00000000010000000000000000'"#,
    );
    let mut tab = Tab::at(&desk, NEAR);
    tab.sign_in("bea@example.com");
    let mut other = Tab::at(&desk, "https://m.studio.example");
    other.cookies.clone_from(&tab.cookies);
    other.token.clone_from(&tab.token);
    assert!(!other.is_in());
    assert_eq!(code(other.renew()), Some(ProblemCode::NeedsSignIn));
    // And nothing was ended by the try.
    assert!(tab.renew().is_ok());
}

#[test]
fn signing_out_ends_the_token_and_the_cookie() {
    let desk = open();
    let mut tab = Tab::at(&desk, NEAR);
    tab.sign_in("bea@example.com");
    let cookies = tab.cookies.clone();
    let outcome = tab.act(&EndSiteSession {});
    assert!(tab.keep(outcome).is_ok());
    assert!(!tab.is_in() && tab.cookies.is_empty());
    tab.cookies = cookies;
    assert_eq!(code(tab.renew()), Some(ProblemCode::NeedsSignIn));
    // Once more does no harm.
    assert!(tab.act(&EndSiteSession {}).is_ok());
    // The cookie alone is enough, when the token is over.
    tab.sign_in("bea@example.com");
    desk.pass(61);
    assert!(tab.act(&EndSiteSession {}).is_ok());
    assert_eq!(code(tab.renew()), Some(ProblemCode::NeedsSignIn));
}

#[test]
fn the_next_to_sign_in_ends_what_the_one_before_left() {
    let desk = open();
    let mut tab = Tab::at(&desk, NEAR);
    tab.sign_in("bea@example.com");
    let mut before = Tab::at(&desk, NEAR);
    before.token.clone_from(&tab.token);
    before.cookies.clone_from(&tab.cookies);
    // Her token is over by then, and the cookie is all that is left.
    tab.token = None;
    tab.sign_in("cleo@example.com");
    assert!(tab.is_in() && !before.is_in());
    assert_eq!(code(before.renew()), Some(ProblemCode::NeedsSignIn));
    assert!(tab.renew().is_ok());
}

const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";

fn asked(return_to: &str) -> GetSiteSignInAsked {
    GetSiteSignInAsked {
        return_to: return_to.to_owned(),
        ..GetSiteSignInAsked::example()
    }
}

/// The code in the address that leads back.
fn grant_of(allowed: &SiteSignInAllowed) -> Token {
    let address = allowed.address.0.reveal();
    let (_, code) = address.split_once("grant_code=").unwrap();
    let code = code.split('&').next().unwrap();
    Token(Secret::new(code.to_owned()))
}

#[test]
fn someone_with_a_second_factor_comes_by_our_own_page() {
    let desk = open();
    let own = desk.sign_in("bea@example.com");
    desk.add_app(&own);
    let mut tab = Tab::at(&desk, NEAR);
    let sent = tab.start("bea@example.com").unwrap();
    let typed = desk.code();
    let answer: SiteSignIn = read(tab.finish(&with_code(&sent, &typed)));
    let url = "https://studio.example/sign-in/for-site".to_owned();
    assert_eq!(answer, SiteSignIn::Continue { url });

    let page = asked("https://www.studio.example/book?class=7");
    let query = serde_urlencoded::to_string(&page).unwrap();
    let shown = desk.with(Some(&own), |ask| {
        let sent = Sent {
            input: Input::Pairs(&query),
            idempotency_key: None,
        };
        answer_to(&desk, ask, sent)
    });
    assert_eq!(
        (shown.name.as_str(), shown.host.as_str()),
        ("Our website", "www.studio.example")
    );
    let address = allow(&desk, &own, &page).address;
    let address = address.0.reveal();
    assert!(address.starts_with("https://www.studio.example/book?class=7&grant_code="));
    assert!(address.ends_with("&state=made-up-by-the-page"));

    let good = show(&allow(&desk, &own, &page), VERIFIER);
    let done = signed_in(tab.finish(&good));
    tab.token = Some(done.token.0.reveal().to_owned());
    assert!(tab.is_in());
    let twice = tab.act(&good);
    assert_eq!(code(twice), Some(ProblemCode::CodeOver));
}

fn allow(desk: &Desk, own: &str, page: &GetSiteSignInAsked) -> SiteSignInAllowed {
    let asked = page.clone();
    read(desk.act(Some(own), &AllowSiteSignIn { asked }))
}

fn show(allowed: &SiteSignInAllowed, verifier: &str) -> FinishSiteSignIn {
    FinishSiteSignIn::Grant {
        grant_code: grant_of(allowed),
        verifier: Token(Secret::new(verifier.to_owned())),
    }
}

#[test]
fn the_code_in_an_address_helps_nobody_who_reads_it() {
    let desk = open();
    let own = desk.sign_in("bea@example.com");
    let page = asked("https://www.studio.example/");
    let tab = Tab::at(&desk, NEAR);
    // Whoever reads the address has not made the verifier, and burns the code.
    let allowed = allow(&desk, &own, &page);
    let stolen = tab.act(&show(&allowed, &VERIFIER.replace('d', "e")));
    assert_eq!(code(stolen), Some(ProblemCode::CodeOver));
    let burnt = tab.act(&show(&allowed, VERIFIER));
    assert_eq!(code(burnt), Some(ProblemCode::CodeOver));
    let allowed = allow(&desk, &own, &page);
    let elsewhere = Tab::at(&desk, FAR).act(&show(&allowed, VERIFIER));
    assert_eq!(code(elsewhere), Some(ProblemCode::CodeOver));
    let allowed = allow(&desk, &own, &page);
    desk.pass(2);
    let late = tab.act(&show(&allowed, VERIFIER));
    assert_eq!(code(late), Some(ProblemCode::CodeOver));
    // A first second step ends what is on its way too.
    let allowed = allow(&desk, &own, &page);
    desk.add_app(&own);
    let ended = tab.act(&show(&allowed, VERIFIER));
    assert_eq!(code(ended), Some(ProblemCode::CodeOver));
}

fn answer_to(desk: &Desk, ask: &Ask<'_>, sent: Sent<'_>) -> SiteSignInAsked {
    read(answer::<GetSiteSignInAsked>(&desk.studio.store, ask, sent))
}

#[test]
fn we_send_nobody_to_an_address_that_is_not_listed() {
    let desk = open();
    let own = desk.sign_in("bea@example.com");
    for (address, expected) in [
        ("https://elsewhere.example/", ProblemCode::OriginNotListed),
        (
            "https://www.studio.example.elsewhere.example/",
            ProblemCode::OriginNotListed,
        ),
        (
            "https://www.studio.example@elsewhere.example/",
            ProblemCode::OriginNotListed,
        ),
        ("http://www.studio.example/", ProblemCode::OriginNotListed),
        // Another website's.
        ("https://other.example.com/", ProblemCode::OriginNotListed),
        (
            "https://www.studio.example\\@elsewhere.example/",
            ProblemCode::WrongFields,
        ),
        ("https://www.studio.example/#a", ProblemCode::WrongFields),
        ("https://www.studio.example/\n", ProblemCode::WrongFields),
        ("javascript:alert(1)", ProblemCode::OriginNotListed),
    ] {
        let allow = AllowSiteSignIn {
            asked: asked(address),
        };
        assert_eq!(
            code(desk.act(Some(&own), &allow)),
            Some(expected),
            "{address}"
        );
    }
    let plain = GetSiteSignInAsked {
        code_challenge_method: "plain".to_owned(),
        ..asked("https://www.studio.example/")
    };
    let outcome = desk.act(Some(&own), &AllowSiteSignIn { asked: plain });
    assert_eq!(code(outcome), Some(ProblemCode::WrongFields));
}

#[test]
fn a_page_learns_why_it_may_not() {
    let desk = open();
    let here = |origin| read::<SiteHere>(Tab::at(&desk, origin).read::<GetSiteHere>());
    let listed = here(NEAR);
    assert!(listed.listed && listed.keeps_sign_in && listed.allows.sign_in);
    assert_eq!(listed.site_id.unwrap().as_str(), SITE);
    assert!(!here(FAR).keeps_sign_in);
    let unknown = here("https://elsewhere.example");
    assert!(!unknown.listed && !unknown.allows.sign_in);
    assert_eq!(unknown.origin.as_deref(), Some("https://elsewhere.example"));
    for origin in [
        "https://elsewhere.example",
        "null",
        "http://www.studio.example",
    ] {
        let outcome = Tab::at(&desk, origin).start("bea@example.com");
        assert_eq!(
            code(outcome),
            Some(ProblemCode::OriginNotListed),
            "{origin}"
        );
    }
    // Without any page at all.
    let start = StartSiteSignIn::example();
    let outcome = desk.act(None, &start);
    assert_eq!(code(outcome), Some(ProblemCode::OriginNotListed));
}

fn send<C: Command>(desk: &Desk, ask: &Ask<'_>, command: &C) -> Outcome {
    let sent = Sent {
        input: Input::Json(&serde_json::to_string(command).unwrap()),
        idempotency_key: Some(KEY),
    };
    execute::<C>(&desk.studio.store, ask, sent)
}

#[test]
fn nobody_pays_where_the_studio_has_not_turned_that_on() {
    let desk = open();
    let mut tab = Tab::at(&desk, NEAR);
    tab.sign_in("bea@example.com");
    let bill = openmind_contract::saved_cards::PayMyBill {
        order_id: Id::example(1),
    };
    let start = openmind_contract::checkout::StartCheckout::example();
    for outcome in [tab.act(&start), tab.act(&bill)] {
        assert_eq!(code(outcome), Some(ProblemCode::TurnedOffHere));
    }
}

#[test]
fn what_the_owner_turns_off_ends_at_once() {
    let change = |origins: &[&str], sign_in| ChangeSite {
        site_id: SITE.parse().unwrap(),
        name: "Our website".into(),
        origins: origins.iter().map(|&one| one.into()).collect(),
        returns: vec![],
        allows: SiteAllows {
            sign_in,
            payment: false,
        },
        version: 1,
    };
    let by_owner = |desk: &Desk, act: &dyn Fn(&Ask<'_>) -> Outcome| {
        let actor = owner(1);
        let ask = Ask {
            now: desk.clock.now(),
            ..desk.studio.ask(&actor)
        };
        assert!(act(&ask).is_ok());
    };
    let live = "SELECT count(*) AS n FROM site_sessions WHERE revoked_at IS NULL";

    let desk = open();
    let (mut near, mut far) = (Tab::at(&desk, NEAR), Tab::at(&desk, FAR));
    near.sign_in("bea@example.com");
    far.sign_in("bea@example.com");
    by_owner(&desk, &|ask| send(&desk, ask, &change(&[NEAR], true)));
    assert!(near.is_in() && !far.is_in());
    assert_eq!(desk.studio.count(live), 1);

    let desk = open();
    let mut near = Tab::at(&desk, NEAR);
    near.sign_in("bea@example.com");
    by_owner(&desk, &|ask| send(&desk, ask, &change(&[NEAR, FAR], false)));
    assert!(!near.is_in());
    assert_eq!(desk.studio.count(live), 0);
    let outcome = near.start("bea@example.com");
    assert_eq!(code(outcome), Some(ProblemCode::TurnedOffHere));

    let desk = open();
    let mut near = Tab::at(&desk, NEAR);
    near.sign_in("bea@example.com");
    let gone = RemoveSite {
        site_id: SITE.parse().unwrap(),
    };
    by_owner(&desk, &|ask| send(&desk, ask, &gone));
    assert!(!near.is_in());
    assert_eq!(desk.studio.count(live), 0);
}

#[test]
fn a_person_sees_and_ends_their_sign_ins_on_websites() {
    let desk = open();
    let mut near = Tab::at(&desk, NEAR);
    let mut far = Tab::at(&desk, FAR);
    near.sign_in("bea@example.com");
    far.sign_in("bea@example.com");
    let own = desk.sign_in("bea@example.com");
    let sites = || read::<Sessions>(desk.read::<ListSessions>(Some(&own))).sites;
    let hosts: Vec<_> = sites().into_iter().map(|one| one.host).collect();
    assert_eq!(hosts, ["www.example.com", "www.studio.example"]);
    let end = EndMySiteSession {
        site_session_id: sites()[0].site_session_id.clone(),
    };
    let stranger = desk.sign_in("cleo@example.com");
    let outcome = desk.act(Some(&stranger), &end);
    assert_eq!(code(outcome), Some(ProblemCode::NotFound));
    assert!(desk.act(Some(&own), &end).is_ok());
    assert!(near.is_in() && !far.is_in());

    // A new password or a first second factor ends them all.
    desk.add_app(&own);
    assert!(!near.is_in());
    assert_eq!(sites(), []);
    assert_eq!(code(near.renew()), Some(ProblemCode::NeedsSignIn));
}

/// It runs in the page of a website where the owner of the whole company is signed in, and tries
/// everything there is.
#[test]
fn a_bad_script_gets_what_a_website_may_have_and_nothing_else() {
    let desk = open();
    desk.studio.script(
        "INSERT INTO role_grants (role_grant_id, person_id, role, granted_at)
         VALUES ('rol_00000000010000000000000000', 'per_00000000010000000000000000', 'owner', 0);
         INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
           is_primary, verified_at)
         VALUES
           ('con_00000000010000000000000000', 'per_00000000010000000000000000', 'email',
            'ana@example.com', 1, 1, 0);",
    );
    let own = desk.sign_in("ana@example.com");
    let me = desk.me(&own).unwrap();
    assert!(me.needs_second_factor && me.roles.is_empty());
    let mut tab = Tab::at(&desk, NEAR);
    tab.sign_in("ana@example.com");
    let own_pages = |tab: &Tab<'_>| {
        for action in actions::all() {
            let input = (action.example)();
            let key = desk.studio.ids.next("a-key-of-one-press");
            let sent = Sent {
                input: Input::Json(&input),
                idempotency_key: Some(&key),
            };
            let outcome = tab.with(|ask| (action.run)(&desk.studio.store, ask, sent));
            let is_kept_out = code(outcome) == Some(ProblemCode::OnOurPagesOnly);
            let name = action.facts.name;
            assert_eq!(
                is_kept_out,
                action.facts.from == CalledFrom::OwnPages,
                "{name}"
            );
        }
    };
    own_pages(&tab);
    // The same without a sign-in, so that nobody signs a visitor in to another account here.
    own_pages(&Tab::at(&desk, NEAR));

    // Neither the full sign-in nor any other token has power on a page of another address.
    let mut tab = Tab::at(&desk, NEAR);
    tab.token = Some(own);
    assert!(!tab.is_in());
    tab.sign_in("ana@example.com");
    let token = tab.token.clone();
    let at = (desk.clock.now(), "https://studio.example");
    let here = caller(&desk.studio.store, token.as_deref(), at).unwrap();
    assert_eq!(here.actor, Actor::Visitor);
    for elsewhere in [FAR, OTHER, "https://elsewhere.example"] {
        let mut other = Tab::at(&desk, elsewhere);
        other.token.clone_from(&token);
        other.cookies.clone_from(&tab.cookies);
        assert!(!other.is_in(), "{elsewhere}");
    }
}
