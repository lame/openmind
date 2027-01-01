//! Signing in on a website of the studio, without leaving it. What comes of it is no sign-in here:
//! it opens only what is marked for websites, as a client, at the one address where it began.

use jiff::Timestamp;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::{CodeSent, StartEmailSignIn, Token};
use openmind_contract::site_sessions::{
    AllowSiteSignIn, EndMySiteSession, EndSiteSession, FinishSiteSignIn, GetSiteSignInAsked,
    RenewSiteSession, SignedInOnSite, SiteCookie, SiteHere, SiteSessionInfo, SiteSessionOver,
    SiteSignIn, SiteSignInAllowed, SiteSignInAsked, SiteVisitor, StartSiteSignIn,
};
use openmind_core::access::{Actor, Need};
use openmind_core::agent::{began_it, is_challenge};
use openmind_core::id::{Id, Person, Site, SiteSession};
use openmind_core::keys::{Purpose, RootKey, token, token_hash};
use openmind_core::secret::Secret;
use openmind_core::sign_in::{
    CODE_LASTS, CODES_WITHIN, CodeCheck, TRIES, Used, after, check_code, code,
};
use openmind_core::site::{Origin, origin_of};
use openmind_core::site_session::{
    DAY_LASTS, GRANT_LASTS, Place, RENEWED_FOR, Renews, TOKEN_LASTS, is_good, read_renewal,
    read_token, renewal, renews, token as token_for,
};
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::repos::sign_in::CodeAsked;
use openmind_ports::repos::site_sessions::{NewSiteCode, NewSiteGrant, SitePlace, SiteSessionRow};
use openmind_ports::repos::sites::SiteRow;
use openmind_ports::repos::{DomainEvent, Repos, Store};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::email::{address_hash, check_sent, from_hash, person_of, read_address};
use super::second_step::ways;
use super::{Caller, may_sign_in};
use crate::action::{Ask, CalledFrom, Command, Facts, Page, Query, Risk, SessionChange, Stop};
use crate::effects::address;
use crate::form::Form;
use crate::levels::level_now;

/// Our page for someone with a second factor, or who prefers another way than the code.
const OUR_PAGE: &str = "/sign-in/for-site";
const LONGEST_STATE: usize = 500;
const LONGEST_ADDRESS: usize = 2_000;

/// What a page with another address than ours brought along.
#[derive(Clone, Copy, Debug)]
pub struct FromPage<'a> {
    pub origin: &'a str,
    pub token: Option<&'a str>,
    /// The key of the website's own server came along, and is good.
    pub is_server: bool,
    /// Those that the browser keeps for websites here: the website's id, and what is kept.
    pub cookies: &'a [(String, String)],
}

/// Who asks from another page than ours. Neither the sign-in of our own pages nor what a program
/// holds counts there, so such a page never has more power than a website may have.
pub fn caller_from(
    store: &dyn Store,
    from: FromPage<'_>,
    root: &RootKey,
    now: Timestamp,
) -> Result<Caller, DbFault> {
    let mut caller = Caller::VISITOR;
    store.look(&mut |repos| {
        let sites = repos.sites().list()?.into_iter();
        let site = sites.into_iter().find(|site| has(site, from.origin));
        if let (Some(site), Some(text)) = (&site, from.token) {
            caller.actor = visitor_on(site, (from.origin, text), repos, (root, now))?;
        }
        let kept = |site: &SiteRow| {
            let mut cookies = from.cookies.iter();
            let found = cookies.find(|(name, _)| name == site.id.as_str());
            found.map(|(_, value)| Secret::new(value.clone()))
        };
        caller.page = Some(Page {
            origin: from.origin.to_owned(),
            is_server: from.is_server,
            cookie: site.as_ref().and_then(kept),
            site,
        });
        Ok(())
    })?;
    Ok(caller)
}

fn has(site: &SiteRow, origin: &str) -> bool {
    site.origins.iter().any(|own| own.as_str() == origin)
}

fn visitor_on(
    site: &SiteRow,
    (origin, text): (&str, &str),
    repos: &dyn Repos,
    (root, now): (&RootKey, Timestamp),
) -> Result<Actor, DbFault> {
    let said = read_token(text).filter(|_| site.allows.sign_in);
    let Some(said) = said else {
        return Ok(Actor::Visitor);
    };
    let place = Place {
        session: &said.session,
        site: &site.id,
        origin,
    };
    if !is_good(root, text, (place, said.ends_at), now) {
        return Ok(Actor::Visitor);
    }
    let row = repos.site_sessions().site_session(&said.session, now)?;
    let row = row.filter(|row| row.site == site.id && row.origin.as_str() == origin);
    Ok(row.map_or(Actor::Visitor, |row| Actor::OnSite {
        person: row.person,
        site: row.site,
        session: row.id,
    }))
}

/// The website that asks, and which of its addresses. It must let visitors sign in.
fn place(ask: &Ask<'_>) -> Result<SitePlace, Stop> {
    let page = ask.page.ok_or(ProblemCode::OriginNotListed)?;
    let site = page.site.as_ref().ok_or(ProblemCode::OriginNotListed)?;
    let mut origins = site.origins.iter();
    let origin = origins.find(|own| own.as_str() == page.origin);
    let origin = origin.ok_or(ProblemCode::OriginNotListed)?;
    if !site.allows.sign_in {
        return Err(ProblemCode::TurnedOffHere.into());
    }
    Ok(SitePlace {
        site: site.id.clone(),
        origin: origin.clone(),
    })
}

impl Command for StartSiteSignIn {
    type Done = CodeSent;
    const FACTS: Facts = Facts {
        name: "start_site_sign_in",
        path: "/api/v1/sites/session/start",
        title: "Ask for a code on a website",
        description: "Sends a code to an email address, with which its owner signs in on the website that asks. The answer does not tell whether anyone has that address.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            email: "ana@example.com".to_owned(),
            language: Some("en".to_owned()),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CodeSent, Stop> {
        let place = place(ask)?;
        let typed = StartEmailSignIn {
            email: self.email.clone(),
            language: self.language.clone(),
        };
        let (email, language) = read_address(&typed, repos)?;
        let subject_hash = address_hash(&email, ask);
        let since = ask.now.saturating_sub(CODES_WITHIN);
        let since = since.unwrap_or(Timestamp::MIN);
        repos.site_sessions().forget_codes(since)?;
        let from_hash = from_hash(&email, ask);
        let asked = CodeAsked {
            subject: &subject_hash,
            from: &from_hash,
        };
        check_sent(repos.site_sessions().site_codes_sent(asked, since)?)?;
        let plain = Secret::new(email.as_str().to_owned());
        let sealed = ask
            .secrets
            .root
            .seal(Purpose::SignInAddress, "", &plain, ask.random());
        let expires_at = after(ask.now, CODE_LASTS);
        let id = ask.new_id()?;
        repos.site_sessions().add_code(
            &NewSiteCode {
                id: Id::clone(&id),
                place,
                subject_hash,
                from_hash,
                address_sealed: sealed.map_err(|_| DbFault::TooLarge)?,
                language: language.as_str().to_owned(),
                tries_left: TRIES,
                expires_at,
            },
            ask.now,
        )?;
        let effect = NewEffect {
            id: ask.new_id()?,
            once_key: format!("site_code:{id}"),
            lane: format!("challenge:{id}"),
            effect: Effect::SendSiteCode(Id::clone(&id)),
            merchant: None,
            run_after: ask.now,
            give_up_at: expires_at,
        };
        repos.effects().add(&effect, ask.now)?;
        Ok(CodeSent {
            challenge_id: id,
            minutes: u8::try_from(CODE_LASTS.as_mins()).unwrap_or(u8::MAX),
        })
    }
}

/// Signs someone in at one address of a website.
fn begin(
    person: Id<Person>,
    place: SitePlace,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SignedInOnSite, Stop> {
    if !may_sign_in(&person, repos)? {
        return Err(Stop::RefusedAndNoted(ProblemCode::SignInBlocked.into()));
    }
    let keeps = place.origin.is_one_site_with(ask.origin);
    let row = open_session(person, (place, keeps), repos, ask)?;
    signed_in(&row, row.renewal, repos, ask)
}

/// Writes down a sign-in at one address of a website. One that stays can be renewed for weeks.
pub(super) fn open_session(
    person: Id<Person>,
    (place, stays): (SitePlace, bool),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SiteSessionRow, DbFault> {
    let lasts = if stays { RENEWED_FOR } else { DAY_LASTS };
    let row = SiteSessionRow {
        id: ask.new_id()?,
        site: place.site,
        person,
        origin: place.origin,
        renewal: stays.then_some(1),
        renewed_at: None,
        created_at: ask.now,
        expires_at: after(ask.now, lasts),
    };
    repos.site_sessions().add_site_session(&row)?;
    let event = DomainEvent::SignedInOnSite {
        person: row.person.clone(),
        site: row.site.clone(),
        session: row.id.clone(),
    };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(row)
}

/// What the page or the server sends for the visitor, and until when.
pub(super) fn token_of(
    row: &SiteSessionRow,
    root: &RootKey,
    now: Timestamp,
) -> (Secret, Timestamp) {
    let place = Place {
        session: &row.id,
        site: &row.site,
        origin: row.origin.as_str(),
    };
    let ends_at = if row.renewal.is_some() {
        after(now, TOKEN_LASTS)
    } else {
        row.expires_at
    };
    // The token says its end in whole seconds.
    let ends_at = Timestamp::from_second(ends_at.as_second()).unwrap_or(ends_at);
    (token_for(root, place, ends_at), ends_at)
}

/// A new token, and the cookie with this number if the browser gets one.
fn signed_in(
    row: &SiteSessionRow,
    cookie: Option<u32>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<SignedInOnSite, Stop> {
    let root = &ask.secrets.root;
    let (token, ends_at) = token_of(row, root, ask.now);
    let name = repos.people().name(&row.person)?;
    Ok(SignedInOnSite {
        token: Token(token),
        site_session_id: row.id.clone(),
        ends_at,
        renews: row.renewal.is_some(),
        new_here: name.is_none_or(|name| name.given.is_empty()),
        cookie: cookie.map(|number| SiteCookie {
            site: row.site.clone(),
            value: renewal(root, &row.id, number),
        }),
    })
}

fn kept(done: &SignedInOnSite) -> SessionChange {
    let cookie = done.cookie.clone();
    cookie.map_or(SessionChange::None, SessionChange::StartOnSite)
}

/// Whose code it is. A wrong one counts.
fn by_code(
    (id, typed): (&Id<openmind_core::id::Challenge>, &str),
    place: &SitePlace,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Person>, Stop> {
    let row = repos.site_sessions().code(id)?;
    // One that was sent for another website opens nothing here.
    let row = row.filter(|row| row.place == *place);
    let row = row.ok_or(ProblemCode::CodeOver)?;
    let root = &ask.secrets.root;
    match check_code(&code(root, id), typed, row.facts, ask.now) {
        CodeCheck::Over => return Err(ProblemCode::CodeOver.into()),
        CodeCheck::Wrong => {
            repos.site_sessions().spend_site_try(id)?;
            return Err(Stop::RefusedAndNoted(ProblemCode::WrongCode.into()));
        }
        CodeCheck::Right => repos.site_sessions().use_up_site(id, ask.now)?,
    }
    person_of(&address(root, Some(&row.address_sealed))?, repos, ask)
}

/// Who came back from our page. The code works once, also when it is shown by someone else.
fn by_grant(
    (grant_code, verifier): (&Token, &Token),
    place: &SitePlace,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Person>, Stop> {
    let hash = token_hash(grant_code.0.reveal());
    let row = repos.site_sessions().grant(&hash)?;
    let row = row.filter(|row| row.facts.used == Used::No && row.facts.expires_at > ask.now);
    let row = row.ok_or(ProblemCode::CodeOver)?;
    repos.site_sessions().use_up_site(&row.id, ask.now)?;
    if row.place == *place && began_it(verifier.0.reveal(), &row.challenge) {
        Ok(row.person)
    } else {
        Err(Stop::RefusedAndNoted(ProblemCode::CodeOver.into()))
    }
}

impl Command for FinishSiteSignIn {
    type Done = SiteSignIn;
    const FACTS: Facts = Facts {
        name: "finish_site_sign_in",
        path: "/api/v1/sites/session/finish",
        title: "Sign in on a website",
        description: "Signs a visitor in on the website that asks, with the emailed code or with what our page gave them. It opens only what a website may do for a client. Someone with a second factor is sent to our page.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const SHOWN_ONCE: bool = true;

    /// Its challenge does not exist, because a real one is made at a sign-in.
    fn example() -> Self {
        Self::Code {
            challenge_id: Id::example(1),
            code: "0123 4567".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SiteSignIn, Stop> {
        let place = place(ask)?;
        let person = match self {
            Self::Code { challenge_id, code } => {
                let person = by_code((challenge_id, code), &place, repos, ask)?;
                if !ways(repos, &person)?.is_empty() {
                    let url = format!("{}{OUR_PAGE}", ask.origin);
                    return Ok(SiteSignIn::Continue { url });
                }
                person
            }
            Self::Grant {
                grant_code,
                verifier,
            } => by_grant((grant_code, verifier), &place, repos, ask)?,
        };
        // Whoever was here before may have been someone else.
        leave(repos, ask)?;
        begin(person, place, repos, ask).map(SiteSignIn::SignedIn)
    }

    fn session(done: &SiteSignIn) -> SessionChange {
        match done {
            SiteSignIn::SignedIn(done) => kept(done),
            SiteSignIn::Continue { .. } => SessionChange::None,
        }
    }
}

/// The sign-in that the browser keeps for the page that asks, and the number of its cookie.
fn by_cookie(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Option<(SiteSessionRow, u32)>, Stop> {
    let page = ask.page.ok_or(ProblemCode::OriginNotListed)?;
    let Some(cookie) = &page.cookie else {
        return Ok(None);
    };
    let Some((id, number)) = read_renewal(&ask.secrets.root, cookie.reveal()) else {
        return Ok(None);
    };
    let row = repos.site_sessions().site_session(&id, ask.now)?;
    // Another address of the same website has the same cookie, and is another place.
    let row = row.filter(|row| row.origin.as_str() == page.origin);
    Ok(row.map(|row| (row, number)))
}

pub(super) fn end(
    row: (&Id<Person>, &Id<SiteSession>),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let (person, session) = row;
    repos.site_sessions().end_site_session(session, ask.now)?;
    let event = DomainEvent::SiteSessionEnded {
        person: person.clone(),
        session: session.clone(),
    };
    repos.events().add(&event, ask.actor, ask.now)
}

/// Ends what this browser holds on the website, by the token and by the cookie.
fn leave(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    if let Actor::OnSite {
        person, session, ..
    } = ask.actor
    {
        end((person, session), repos, ask)?;
    }
    if let Some((row, _)) = by_cookie(repos, ask)? {
        end((&row.person, &row.id), repos, ask)?;
    }
    Ok(())
}

impl Command for RenewSiteSession {
    type Done = SignedInOnSite;
    const FACTS: Facts = Facts {
        name: "renew_site_session",
        path: "/api/v1/sites/session/renew",
        title: "Stay signed in on a website",
        description: "Gives the page the next token, if this browser is still signed in on the website. It has to be asked with the browser's credentials, and works only where the website and this address are under the same name.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SignedInOnSite, Stop> {
        place(ask)?;
        let found = by_cookie(repos, ask)?;
        let (row, brought) = found.ok_or(ProblemCode::NeedsSignIn)?;
        let newest = row.renewal.ok_or(ProblemCode::NeedsSignIn)?;
        match renews(brought, (newest, row.renewed_at), ask.now) {
            Renews::With(next) => {
                let until = after(ask.now, RENEWED_FOR);
                repos
                    .site_sessions()
                    .renew(&row.id, next, (ask.now, until))?;
                signed_in(&row, Some(next), repos, ask)
            }
            Renews::TokenOnly => signed_in(&row, None, repos, ask),
            Renews::Stolen => {
                end((&row.person, &row.id), repos, ask)?;
                Err(Stop::RefusedAndNoted(ProblemCode::NeedsSignIn.into()))
            }
        }
    }

    fn session(done: &SignedInOnSite) -> SessionChange {
        kept(done)
    }
}

impl Command for EndSiteSession {
    type Done = SiteSessionOver;
    const FACTS: Facts = Facts {
        name: "end_site_session",
        path: "/api/v1/sites/session/end",
        title: "Sign out on a website",
        description: "Ends the sign-in of the visitor on the website that asks, and what this browser keeps of it.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SiteSessionOver, Stop> {
        let place = place(ask)?;
        leave(repos, ask)?;
        Ok(SiteSessionOver {
            site: Some(place.site),
        })
    }

    fn session(done: &SiteSessionOver) -> SessionChange {
        let site = done.site.clone();
        site.map_or(SessionChange::None, SessionChange::EndOnSite)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSiteVisitor {}

impl Query for GetSiteVisitor {
    type Answer = SiteVisitor;
    const FACTS: Facts = Facts {
        name: "get_site_visitor",
        path: "/api/v1/sites/session/who",
        title: "Who is signed in on a website",
        description: "The name and level of the visitor who is signed in on the website, and how many forms they still have to fill in on our own pages.",
        from: CalledFrom::StudioSites,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SiteVisitor, Stop> {
        let person = ask.person()?;
        let name = repos.people().name(person)?.ok_or(ProblemCode::NotFound)?;
        let forms = repos.forms().asked_of(person, ask.now)?.len();
        Ok(SiteVisitor {
            given_name: name.given,
            family_name: name.family,
            level: level_now(repos, person, ask.now)?,
            forms_to_sign: u32::try_from(forms).unwrap_or(u32::MAX),
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSiteHere {}

impl Query for GetSiteHere {
    type Answer = SiteHere;
    const FACTS: Facts = Facts {
        name: "get_site_here",
        path: "/api/v1/public/sites/here",
        title: "What this page may do",
        description: "Says which address the page that asks has for us, whether the studio wrote it down as its website, and what visitors may do there. Ask it when a call from a page fails without an answer.",
        from: CalledFrom::StudioSites,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, _repos: &dyn Repos, ask: &Ask<'_>) -> Result<SiteHere, Stop> {
        let site = ask.page.and_then(|page| page.site.as_ref());
        let origin = ask.page.map(|page| page.origin.clone());
        let mut origins = site.iter().flat_map(|site| &site.origins);
        let own = origins.find(|own| Some(own.as_str()) == origin.as_deref());
        Ok(SiteHere {
            listed: site.is_some(),
            site_id: site.map(|site| site.id.clone()),
            allows: site.map(|site| site.allows).unwrap_or_default(),
            keeps_sign_in: own.is_some_and(|own| own.is_one_site_with(ask.origin)),
            origin,
        })
    }
}

/// The website, and which of its addresses the person goes back to. Before that is sure, nobody is
/// sent anywhere.
fn asked_by(asked: &GetSiteSignInAsked, repos: &dyn Repos) -> Result<(SiteRow, Origin), Stop> {
    let mut form = Form::default();
    let is_whole = asked.return_to.len() <= LONGEST_ADDRESS
        && !asked.return_to.contains(['#', '\\'])
        && asked.return_to.bytes().all(|byte| byte.is_ascii_graphic());
    form.check("return_to", is_whole);
    let state = asked.state.as_deref().unwrap_or_default();
    form.check("state", state.len() <= LONGEST_STATE);
    form.check("code_challenge", is_challenge(&asked.code_challenge));
    form.check(
        "code_challenge_method",
        asked.code_challenge_method == "S256",
    );
    form.finish()?;
    let mut sites = repos.sites().list()?.into_iter();
    let site = sites.find(|site| site.id == asked.site_id);
    let site = site.ok_or(ProblemCode::OriginNotListed)?;
    let mut origins = site.origins.iter();
    let origin = origins.find(|own| Some(own.as_str()) == origin_of(&asked.return_to));
    let origin = origin.cloned().ok_or(ProblemCode::OriginNotListed)?;
    if site.allows.sign_in {
        Ok((site, origin))
    } else {
        Err(ProblemCode::TurnedOffHere.into())
    }
}

/// Without `https://`, as people know it.
pub(super) fn host(origin: &Origin) -> String {
    origin.as_str().trim_start_matches("https://").to_owned()
}

fn example_asked() -> GetSiteSignInAsked {
    GetSiteSignInAsked {
        site_id: Id::example(1),
        return_to: "https://www.example.com/book".to_owned(),
        state: Some("made-up-by-the-page".to_owned()),
        code_challenge: "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM".to_owned(),
        code_challenge_method: "S256".to_owned(),
    }
}

impl Query for GetSiteSignInAsked {
    type Answer = SiteSignInAsked;
    const FACTS: Facts = Facts {
        name: "get_site_sign_in_asked",
        path: "/api/v1/sites/session/asked",
        title: "Which website asks for a sign-in",
        description: "Names the website that sent the person to our page to sign in there.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        example_asked()
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<SiteSignInAsked, Stop> {
        let (site, origin) = asked_by(self, repos)?;
        Ok(SiteSignInAsked {
            name: site.name,
            host: host(&origin),
        })
    }
}

impl Command for AllowSiteSignIn {
    type Done = SiteSignInAllowed;
    const FACTS: Facts = Facts {
        name: "allow_site_sign_in",
        path: "/api/v1/sites/session/allow",
        title: "Sign in on a website",
        description: "The person who is signed in here also signs in on the website that sent them. The answer is the address to go back to, with a code in it that only that page can use, once and for two minutes.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            asked: example_asked(),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SiteSignInAllowed, Stop> {
        let (site, origin) = asked_by(&self.asked, repos)?;
        let grant_code = token(ask.random());
        repos.site_sessions().add_grant(
            &NewSiteGrant {
                id: ask.new_id()?,
                place: SitePlace {
                    site: site.id,
                    origin,
                },
                code_hash: token_hash(grant_code.reveal()),
                person: ask.person()?.clone(),
                challenge: self.asked.code_challenge.clone(),
                expires_at: after(ask.now, GRANT_LASTS),
            },
            ask.now,
        )?;
        let mut pairs = vec![("grant_code", grant_code.reveal())];
        pairs.extend(self.asked.state.as_deref().map(|state| ("state", state)));
        let address = back_with(&self.asked.return_to, &pairs);
        Ok(SiteSignInAllowed {
            address: Token(Secret::new(address)),
        })
    }
}

/// An address of a website with more behind its `?`.
pub(super) fn back_with(address: &str, pairs: &[(&str, &str)]) -> String {
    let more = serde_urlencoded::to_string(pairs).unwrap_or_default();
    let joint = match (more.is_empty(), address.contains('?')) {
        (true, _) => "",
        (false, true) => "&",
        (false, false) => "?",
    };
    format!("{address}{joint}{more}")
}

/// Where a person is signed in on the studio's websites.
pub fn sessions_of(
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Vec<SiteSessionInfo>, DbFault> {
    let rows = repos.site_sessions().site_sessions_of(person, ask.now)?;
    let items = rows.into_iter().map(|row| SiteSessionInfo {
        host: host(&row.origin),
        site_session_id: row.id,
        created_at: row.created_at,
        expires_at: row.expires_at,
    });
    Ok(items.collect())
}

impl Command for EndMySiteSession {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_my_site_session",
        path: "/api/v1/auth/sessions/end-on-site",
        title: "Sign out on another website",
        description: "Ends one sign-in of the person who asks on a website of the studio.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    /// It does not exist, because a real one is made at a sign-in.
    fn example() -> Self {
        Self {
            site_session_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        let row = repos
            .site_sessions()
            .site_session(&self.site_session_id, ask.now)?;
        let row = row.filter(|row| row.person == *person);
        let row = row.ok_or(ProblemCode::NotFound)?;
        end((person, &row.id), repos, ask)?;
        Ok(Done {})
    }
}

/// The calls that set, read or clear what the browser keeps, so a page asks them with its
/// credentials.
pub const WITH_COOKIE: [&str; 3] = [
    FinishSiteSignIn::FACTS.path,
    RenewSiteSession::FACTS.path,
    EndSiteSession::FACTS.path,
];

/// The name of what the browser keeps for one website.
pub fn cookie_name(site: &Id<Site>) -> String {
    format!("{COOKIE}{site}")
}

/// `__Host-` makes the browser keep it to this exact address, and take it from no other.
pub const COOKIE: &str = "__Host-openmind-site-";
