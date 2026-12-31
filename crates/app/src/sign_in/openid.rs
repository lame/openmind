//! Signing in on a website with its own server, by the standard that such servers know (`OpenID`
//! Connect). The person says yes on our page, and the server fetches who they are with the code they
//! bring. What it gets is a sign-in on that website, as in [`super::on_site`], and never one here.

pub mod server;

use jiff::Timestamp;
use openmind_contract::openid::{
    AllowOpenId, GetOpenIdAsked, GetOpenIdSignOut, OpenIdAllowed, OpenIdAsked, OpenIdQuestion,
    OpenIdSignOut,
};
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::{Actor, Need};
use openmind_core::agent::is_challenge;
use openmind_core::id::Id;
use openmind_core::keys::{token, token_hash};
use openmind_core::openid::{
    ISSUER, OPENID_CODE_LASTS, OpenIdScope, is_too_long_ago, read_scopes, said_audience,
};
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_core::site::{Origin, origin_of};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::openid::OpenIdCode;
use openmind_ports::repos::sites::SiteRow;

use super::on_site::{back_with, host};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::form::Form;

/// Of what the website wants back.
const LONGEST_WORDS: usize = 500;

/// A website, one of its addresses, and what it may be told.
struct Asks {
    site: SiteRow,
    origin: Origin,
    scopes: Vec<OpenIdScope>,
}

/// The address of the website's that this address to go back to is at. It must be one that the
/// studio wrote down to go back to, letter for letter, and at the website itself.
fn origin_at(site: &SiteRow, address: &str) -> Option<Origin> {
    let is_listed = site.returns.iter().any(|own| own == address);
    let mut origins = site.origins.iter();
    let origin = origins.find(|own| Some(own.as_str()) == origin_of(address));
    origin.filter(|_| is_listed).cloned()
}

/// Which website asks. Before that is sure, and that the address is its own, nobody is sent there.
fn asked_by(asked: &GetOpenIdAsked, repos: &dyn Repos) -> Result<Asks, Stop> {
    let mut form = Form::default();
    let state = asked.state.as_deref().unwrap_or_default();
    form.check("state", state.len() <= LONGEST_WORDS);
    form.finish()?;
    let mut sites = repos.sites().list()?.into_iter();
    let site = sites.find(|site| site.id.as_str() == asked.client_id);
    let site = site.ok_or(ProblemCode::OriginNotListed)?;
    let origin = origin_at(&site, &asked.redirect_uri).ok_or(ProblemCode::OriginNotListed)?;
    if !site.allows.sign_in {
        return Err(ProblemCode::TurnedOffHere.into());
    }
    let scopes = read_scopes(asked.scope.as_deref().unwrap_or_default());
    Ok(Asks {
        site,
        origin,
        scopes,
    })
}

fn age(asked: &GetOpenIdAsked) -> Result<Option<u32>, &'static str> {
    let read = asked.max_age.as_deref().map(str::parse).transpose();
    read.map_err(|_| "invalid_request")
}

fn prompts(asked: &GetOpenIdAsked, word: &str) -> bool {
    let words = asked.prompt.as_deref().unwrap_or_default();
    words.split(' ').any(|said| said == word)
}

/// Whether the answer will be tied to the browser that asked.
fn is_tied(asked: &GetOpenIdAsked) -> bool {
    let nonce = asked.nonce.as_deref();
    let nonce_fits = nonce.is_none_or(|nonce| !nonce.is_empty() && nonce.len() <= LONGEST_WORDS);
    let (challenge, method) = (
        asked.code_challenge.as_deref(),
        asked.code_challenge_method.as_deref(),
    );
    let challenge_fits = match challenge {
        Some(challenge) => method == Some("S256") && is_challenge(challenge),
        // Without either of the two, a code could be put into someone else's browser.
        None => method.is_none() && nonce.is_some(),
    };
    nonce_fits && challenge_fits
}

/// What is wrong with the request, in the word of the standard that the website is sent back.
fn wrong_with(asked: &GetOpenIdAsked, scopes: &[OpenIdScope]) -> Option<&'static str> {
    let mode = asked.response_mode.as_deref();
    if asked.response_type.as_deref() != Some("code") {
        Some("unsupported_response_type")
    } else if !scopes.contains(&OpenIdScope::Openid) {
        Some("invalid_scope")
    } else if !is_tied(asked) || mode.is_some_and(|mode| mode != "query") {
        Some("invalid_request")
    } else {
        age(asked).err()
    }
}

/// What we are called in this protocol.
fn issuer(ask: &Ask<'_>) -> String {
    format!("{}{ISSUER}", ask.origin)
}

/// The address to go back to, with an answer.
fn back(asked: &GetOpenIdAsked, answer: (&str, &str), ask: &Ask<'_>) -> Token {
    let issuer = issuer(ask);
    let mut pairs = vec![answer];
    pairs.extend(asked.state.as_deref().map(|state| ("state", state)));
    // So that the website can tell our answer from that of another such service (RFC 9207).
    pairs.push(("iss", &issuer));
    Token(Secret::new(back_with(&asked.redirect_uri, &pairs)))
}

/// When the person who asks last showed who they are.
fn signed_in_at(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Option<Timestamp>, DbFault> {
    let Actor::Person { id, .. } = ask.actor else {
        return Ok(None);
    };
    let sessions = repos.sign_in().sessions_of(id, ask.now)?;
    let mut sessions = sessions.into_iter();
    let own = sessions.find(|session| Some(&session.id) == ask.session);
    Ok(own.map(|session| session.created_at))
}

/// Whether the website wants a newer sign-in than this one.
fn wants_newer(asked: &GetOpenIdAsked, signed_in_at: Timestamp, now: Timestamp) -> bool {
    let wants = (prompts(asked, "login"), age(asked).ok().flatten());
    is_too_long_ago(signed_in_at, wants, now)
}

fn example_asked() -> GetOpenIdAsked {
    GetOpenIdAsked {
        client_id: Id::<openmind_core::id::Site>::example(1).to_string(),
        redirect_uri: "https://www.example.com/thank-you".to_owned(),
        response_type: Some("code".to_owned()),
        response_mode: None,
        scope: Some("openid email profile".to_owned()),
        state: Some("made-up-by-the-website".to_owned()),
        nonce: Some("made-up-as-well".to_owned()),
        code_challenge: Some("E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM".to_owned()),
        code_challenge_method: Some("S256".to_owned()),
        prompt: None,
        max_age: None,
    }
}

impl Query for GetOpenIdAsked {
    type Answer = OpenIdAsked;
    const FACTS: Facts = Facts {
        name: "get_openid_asked",
        path: "/api/v1/sites/openid/asked",
        title: "Which website asks who someone is",
        description: "Names the website that sent the person to our page to sign in there by OpenID Connect, and what it wants to know.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        example_asked()
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OpenIdAsked, Stop> {
        let Asks {
            site,
            origin,
            scopes,
        } = asked_by(self, repos)?;
        let signed_in_at = signed_in_at(repos, ask)?;
        let is_in = signed_in_at.is_some_and(|at| !wants_newer(self, at, ask.now));
        let no = match wrong_with(self, &scopes) {
            // We never let a website know who is there without asking them.
            None if prompts(self, "none") && is_in => Some("interaction_required"),
            None if prompts(self, "none") => Some("login_required"),
            wrong => wrong,
        };
        if let Some(word) = no {
            let address = back(self, ("error", word), ask);
            return Ok(OpenIdAsked::GoBack { address });
        }
        Ok(OpenIdAsked::Ask(OpenIdQuestion {
            name: site.name,
            host: host(&origin),
            scopes,
            sign_in_again: signed_in_at.is_some() && !is_in,
            refuse: back(self, ("error", "access_denied"), ask),
        }))
    }
}

impl Command for AllowOpenId {
    type Done = OpenIdAllowed;
    const FACTS: Facts = Facts {
        name: "allow_openid",
        path: "/api/v1/sites/openid/allow",
        title: "Tell a website who I am",
        description: "The person who is signed in here also signs in on the website that sent them, by OpenID Connect. The answer is the address to go back to, with a code in it that only that website's server can use, once and for two minutes.",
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

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OpenIdAllowed, Stop> {
        let asked = &self.asked;
        let Asks { site, scopes, .. } = asked_by(asked, repos)?;
        if wrong_with(asked, &scopes).is_some() {
            return Err(ProblemCode::UnreadableRequest.into());
        }
        let signed_in_at = signed_in_at(repos, ask)?.ok_or(ProblemCode::NeedsSignIn)?;
        if wants_newer(asked, signed_in_at, ask.now) {
            return Err(ProblemCode::NeedsFreshSignIn.into());
        }
        let since = ask.now.saturating_sub(OPENID_CODE_LASTS);
        repos
            .openid()
            .forget_openid_codes(since.unwrap_or(Timestamp::MIN))?;
        let code = token(ask.random());
        repos.openid().add_openid_code(
            &OpenIdCode {
                code_hash: token_hash(code.reveal()),
                site: site.id,
                person: ask.person()?.clone(),
                callback: asked.redirect_uri.clone(),
                scopes,
                nonce: asked.nonce.clone(),
                challenge: asked.code_challenge.clone(),
                signed_in_at,
                expires_at: after(ask.now, OPENID_CODE_LASTS),
            },
            ask.now,
        )?;
        Ok(OpenIdAllowed {
            address: back(asked, ("code", code.reveal()), ask),
        })
    }
}

impl Query for GetOpenIdSignOut {
    type Answer = OpenIdSignOut;
    const FACTS: Facts = Facts {
        name: "get_openid_sign_out",
        path: "/api/v1/sites/openid/sign-out",
        title: "Which website signed someone out",
        description: "Names the website that sent the person to our page after it signed them out, and where they go back to.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            client_id: Some(Id::<openmind_core::id::Site>::example(1).to_string()),
            post_logout_redirect_uri: Some("https://www.example.com/thank-you".to_owned()),
            ..Self::default()
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<OpenIdSignOut, Stop> {
        // Neither proves anything, so what comes of it is only an address that the studio wrote down.
        let hinted = self.id_token_hint.as_ref();
        let hinted = hinted.and_then(|hint| said_audience(hint.0.reveal()));
        let id = self.client_id.clone().or(hinted);
        let mut sites = repos.sites().list()?.into_iter();
        let site = sites.find(|site| Some(site.id.as_str()) == id.as_deref());
        let state = self.state.as_deref();
        let state = state.filter(|state| state.len() <= LONGEST_WORDS);
        let pairs: Vec<_> = state.map(|state| ("state", state)).into_iter().collect();
        let asked = self.post_logout_redirect_uri.as_deref();
        let address = site
            .as_ref()
            .zip(asked)
            .filter(|(site, address)| origin_at(site, address).is_some())
            .map(|(_, address)| back_with(address, &pairs));
        Ok(OpenIdSignOut {
            name: site.map(|site| site.name),
            address,
        })
    }
}
