//! Passkeys: signing in with one, adding and removing them.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use jiff::Timestamp;
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::{
    FinishPasskey, FinishPasskeySignIn, PasskeyAsk, PasskeyInfo, PasskeyProof,
    PasskeySignInStarted, PasskeyStarted, Passkeys, RecoveryCodes, RemovePasskey, SignedIn,
    StartPasskey, StartPasskeySignIn,
};
use openmind_core::access::Need;
use openmind_core::id::{Challenge, Id, Person};
use openmind_core::keys::Purpose;
use openmind_core::passkey::{
    ALGORITHMS, Expected, Made, NotGood, PublicPasskey, Shown, check_new, check_use, site,
};
use openmind_core::sign_in::{CODE_LASTS, CODES_WITHIN, Client, Proof, TRIES, Used, after};
use openmind_ports::database::DbFault;
use openmind_ports::effects::Notice;
use openmind_ports::repos::Repos;
use openmind_ports::repos::factors::Passkey;
use openmind_ports::repos::sign_in::{ChallengeData, ChallengeKind, ChallengeRow, NewChallenge};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{recovery, start_session, started};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, SessionChange, Stop};
use crate::form::{Form, LONGEST_NAME};

/// What the device signs. Worked out from the id, so it is stored nowhere.
fn challenge_bytes(id: &Id<Challenge>, ask: &Ask<'_>) -> [u8; 32] {
    let root = &ask.secrets.root;
    root.mark(Purpose::PasskeyChallenge, id.as_str())
}

fn challenge_text(id: &Id<Challenge>, ask: &Ask<'_>) -> String {
    URL_SAFE_NO_PAD.encode(challenge_bytes(id, ask))
}

/// The passkeys of a person that would end a second step, if they have any.
pub fn ask_for(
    id: &Id<Challenge>,
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<PasskeyAsk>, DbFault> {
    let credential_ids = ids_of(person, repos)?;
    Ok((!credential_ids.is_empty()).then(|| PasskeyAsk {
        challenge: challenge_text(id, ask),
        site: site(ask.origin).to_owned(),
        credential_ids,
    }))
}

fn ids_of(person: &Id<Person>, repos: &dyn Repos) -> Result<Vec<String>, DbFault> {
    let passkeys = repos.factors().passkeys_of(person)?.into_iter();
    Ok(passkeys.map(|passkey| passkey.key.credential_id).collect())
}

/// Whose passkey was shown for a challenge. `None` if it is not good.
pub fn owner(
    challenge: &Id<Challenge>,
    proof: &PasskeyProof,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Option<Id<Person>>, DbFault> {
    let id = proof.credential_id.trim_end_matches('=');
    let Some(known) = repos.factors().passkey(id)? else {
        return Ok(None);
    };
    let shown = Shown {
        client_data: &proof.client_data,
        authenticator_data: &proof.authenticator_data,
        signature: &proof.signature,
    };
    let expected = Expected {
        challenge: &challenge_bytes(challenge, ask),
        origin: ask.origin,
    };
    let Ok(count) = check_use(shown, &known.key, expected) else {
        return Ok(None);
    };
    repos.factors().use_passkey(id, count, ask.now)?;
    Ok(Some(known.person))
}

fn begin(
    kind: ChallengeKind,
    person: Option<Id<Person>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<Challenge>, DbFault> {
    let since = ask.now.saturating_sub(CODES_WITHIN);
    let since = since.unwrap_or(Timestamp::MIN);
    repos.sign_in().forget_challenges(since)?;
    let id: Id<Challenge> = ask.new_id()?;
    repos.sign_in().add_challenge(&NewChallenge {
        id: id.clone(),
        kind,
        subject_hash: String::new(),
        data: ChallengeData {
            person,
            session: ask.session.cloned(),
            ..ChallengeData::default()
        },
        tries_left: TRIES,
        expires_at: after(ask.now, CODE_LASTS),
    })?;
    Ok(id)
}

fn open_one(
    kind: ChallengeKind,
    id: &Id<Challenge>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<ChallengeRow, Stop> {
    let found = repos.sign_in().challenge(kind, id)?.filter(|row| {
        row.facts.used == Used::No && row.facts.tries_left > 0 && row.facts.expires_at > ask.now
    });
    Ok(found.ok_or(ProblemCode::CodeOver)?)
}

impl Command for StartPasskeySignIn {
    type Done = PasskeySignInStarted;
    const FACTS: Facts = Facts {
        name: "start_passkey_sign_in",
        path: "/api/v1/auth/passkey/start",
        title: "Begin a sign-in with a passkey",
        description: "Gives what the browser or phone needs to ask for any passkey of this studio.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PasskeySignInStarted, Stop> {
        let id = begin(ChallengeKind::PasskeySignIn, None, repos, ask)?;
        Ok(PasskeySignInStarted {
            passkey: PasskeyAsk {
                challenge: challenge_text(&id, ask),
                site: site(ask.origin).to_owned(),
                credential_ids: Vec::new(),
            },
            challenge_id: id,
        })
    }
}

impl Command for FinishPasskeySignIn {
    type Done = SignedIn;
    const FACTS: Facts = Facts {
        name: "finish_passkey_sign_in",
        path: "/api/v1/auth/passkey/finish",
        title: "Sign in with a passkey",
        description: "Signs in the person whose passkey was shown. It counts as two factors, so nothing more is asked.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;
    const SHOWN_ONCE: bool = true;

    /// Its challenge does not exist, because a real one is made at a sign-in.
    fn example() -> Self {
        Self {
            challenge_id: Id::example(1),
            passkey: PasskeyProof {
                credential_id: "AAAA".to_owned(),
                client_data: "AAAA".to_owned(),
                authenticator_data: "AAAA".to_owned(),
                signature: "AAAA".to_owned(),
            },
            client: Client::Web,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<SignedIn, Stop> {
        let kind = ChallengeKind::PasskeySignIn;
        let challenge = open_one(kind, &self.challenge_id, repos, ask)?;
        let Some(person) = owner(&challenge.id, &self.passkey, repos, ask)? else {
            repos.sign_in().spend_try(&challenge.id)?;
            return Err(Stop::RefusedAndNoted(ProblemCode::WrongCode.into()));
        };
        repos.sign_in().use_up(&challenge.id, ask.now)?;
        start_session(repos, ask, person, (self.client, Proof::Passkey))
    }

    fn session(done: &SignedIn) -> SessionChange {
        started(done)
    }
}

impl Command for StartPasskey {
    type Done = PasskeyStarted;
    const FACTS: Facts = Facts {
        name: "start_passkey",
        path: "/api/v1/auth/passkeys/start",
        title: "Begin to add a passkey",
        description: "Gives what the browser or phone needs to make a passkey, for someone who signed in within the last 10 minutes.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<PasskeyStarted, Stop> {
        let person = ask.person()?;
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let name = repos.people().name(person)?.ok_or(ProblemCode::NotFound)?;
        let mailbox = repos.people().mailbox(person)?;
        let kind = ChallengeKind::PasskeyRegister;
        let id = begin(kind, Some(person.clone()), repos, ask)?;
        Ok(PasskeyStarted {
            challenge: challenge_text(&id, ask),
            challenge_id: id,
            site: site(ask.origin).to_owned(),
            account: mailbox.map_or_else(
                || company.name.clone(),
                |mailbox| mailbox.email.as_str().to_owned(),
            ),
            company_name: company.name,
            person_id: person.clone(),
            person_name: format!("{} {}", name.given, name.family).trim().to_owned(),
            algorithms: ALGORITHMS.to_vec(),
            credential_ids: ids_of(person, repos)?,
        })
    }
}

impl Command for FinishPasskey {
    type Done = RecoveryCodes;
    const FACTS: Facts = Facts {
        name: "finish_passkey",
        path: "/api/v1/auth/passkeys/finish",
        title: "Add a passkey",
        description: "Keeps the passkey that the browser or phone just made. With the first second factor come the recovery codes, and every other browser and phone is signed out.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    /// Its challenge does not exist, because a real one is made just before.
    fn example() -> Self {
        Self {
            challenge_id: Id::example(1),
            label: "Ana's phone".to_owned(),
            client_data: "AAAA".to_owned(),
            authenticator_data: "AAAA".to_owned(),
            public_key: "AAAA".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<RecoveryCodes, Stop> {
        let person = ask.person()?;
        let mut form = Form::default();
        let label = form.text("label", &self.label, LONGEST_NAME);
        form.finish()?;
        let kind = ChallengeKind::PasskeyRegister;
        let challenge = open_one(kind, &self.challenge_id, repos, ask)?;
        if challenge.data.person.as_ref() != Some(person)
            || challenge.data.session.as_ref() != ask.session
        {
            return Err(ProblemCode::CodeOver.into());
        }
        let key = made(self, &challenge.id, ask).map_err(|_| ProblemCode::WrongCode)?;
        if repos.factors().passkey(&key.credential_id)?.is_some() {
            return Err(ProblemCode::AlreadyThere.into());
        }
        repos.sign_in().use_up(&challenge.id, ask.now)?;
        repos.factors().add_passkey(&Passkey {
            key,
            person: person.clone(),
            label,
            created_at: ask.now,
            last_used_at: None,
        })?;
        recovery::added(person, Proof::Passkey, Notice::PasskeyAdded, repos, ask)
    }
}

fn made(
    sent: &FinishPasskey,
    challenge: &Id<Challenge>,
    ask: &Ask<'_>,
) -> Result<PublicPasskey, NotGood> {
    let made = Made {
        client_data: &sent.client_data,
        authenticator_data: &sent.authenticator_data,
        public_key: &sent.public_key,
    };
    let expected = Expected {
        challenge: &challenge_bytes(challenge, ask),
        origin: ask.origin,
    };
    check_new(made, expected)
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListPasskeys {}

impl Query for ListPasskeys {
    type Answer = Passkeys;
    const FACTS: Facts = Facts {
        name: "list_passkeys",
        path: "/api/v1/auth/passkeys",
        title: "My passkeys",
        description: "The passkeys of the person who asks, and when each was last used.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Passkeys, Stop> {
        let rows = repos.factors().passkeys_of(ask.person()?)?;
        let items = rows.into_iter().map(|row| PasskeyInfo {
            credential_id: row.key.credential_id,
            label: row.label,
            created_at: row.created_at,
            last_used_at: row.last_used_at,
        });
        Ok(Passkeys {
            items: items.collect(),
        })
    }
}

impl Command for RemovePasskey {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_passkey",
        path: "/api/v1/auth/passkeys/remove",
        title: "Remove a passkey",
        description: "Ends the use of one passkey. It needs the second factor of the last 10 minutes.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    /// It does not exist, because a real one is made by a device.
    fn example() -> Self {
        Self {
            credential_id: "AAAA".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        let factors = repos.factors();
        if factors.remove_passkey(person, &self.credential_id)? == 0 {
            return Err(ProblemCode::NotFound.into());
        }
        recovery::removed(person, Notice::PasskeyRemoved, repos, ask)?;
        Ok(Done {})
    }
}
