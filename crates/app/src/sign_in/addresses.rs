//! The email addresses that a person keeps themselves. Each is proven with a code before it counts,
//! and the main address before hears of every change. Whoever works here shows a second factor first:
//! an address that someone else added with the mailbox alone would stay.

use openmind_contract::accounts::{
    FinishMyEmail, MakeMyMainEmail, MyEmails, RemoveMyEmail, RemoveMyService, SignOutElsewhere,
    StartMyEmail,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::{CodeSent, StartEmailSignIn};
use openmind_core::access::Need;
use openmind_core::contact::Email;
use openmind_core::id::{ContactPoint, Id, Person};
use openmind_core::keys::Purpose;
use openmind_core::outside::Provider;
use openmind_core::secret::Secret;
use openmind_core::sign_in::{CODE_LASTS, CodeCheck, TRIES, after, check_code, code};
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect, Notice};
use openmind_ports::repos::directory::{ContactRow, Reach};
use openmind_ports::repos::people::{NewEmail, SignsIn};
use openmind_ports::repos::sign_in::{ChallengeData, ChallengeKind, CodeAsked, NewChallenge};
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::email::{address_hash, from_hash, limit_codes, read_address};
use super::{end_all, tell_at, ways_changed};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::effects::address;
use crate::people::contact;

/// Of one person. Nobody needs more, and each is one more mailbox that opens the account.
const MOST_EMAILS: usize = 10;

fn emails_of(person: &Id<Person>, repos: &dyn Repos) -> Result<Vec<ContactRow>, DbFault> {
    let mut rows = repos.directory().contacts(person)?;
    rows.retain(|row| matches!(row.reach, Reach::Email(_)));
    Ok(rows)
}

fn own(id: &Id<ContactPoint>, rows: &[ContactRow]) -> Result<ContactRow, Stop> {
    let row = rows.iter().find(|row| row.id == *id).cloned();
    Ok(row.ok_or(ProblemCode::NotFound)?)
}

/// Tells the main address, as it is before the change.
fn tell_main(
    rows: &[ContactRow],
    (person, notice): (&Id<Person>, Notice),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let main = rows.iter().find(|row| row.is_main);
    if let Some(Reach::Email(address)) = main.map(|row| &row.reach) {
        tell_at(address, (person, notice), repos, ask)?;
    }
    Ok(())
}

fn note(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let person = person.clone();
    let event = DomainEvent::ContactsChanged { person };
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListMyEmails {}

impl Query for ListMyEmails {
    type Answer = MyEmails;
    const FACTS: Facts = Facts {
        name: "list_my_emails",
        path: "/api/v1/auth/emails",
        title: "My email addresses",
        description: "The addresses of the person who asks: which sign them in, and to which one the studio writes. Also the other services that sign them in.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MyEmails, Stop> {
        let person = ask.person()?;
        let rows = emails_of(person, repos)?.into_iter();
        let is_shut = repos.people().is_shut(person)?;
        Ok(MyEmails {
            items: rows.map(|row| contact(row, is_shut)).collect(),
            services: repos.accounts().services_of(person)?,
        })
    }
}

impl Command for StartMyEmail {
    type Done = CodeSent;
    const FACTS: Facts = Facts {
        name: "start_my_email",
        path: "/api/v1/auth/emails/start",
        title: "Add an email address of mine",
        description: "Sends a code to an address that the person who asks wants to sign in with.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            email: "ana.diaz@example.com".to_owned(),
            language: Some("en".to_owned()),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<CodeSent, Stop> {
        ask.check_not_held_back()?;
        let person = ask.person()?;
        let typed = StartEmailSignIn {
            email: self.email.clone(),
            language: self.language.clone(),
        };
        let (email, language) = read_address(&typed, repos)?;
        let (subject, from) = (address_hash(&email, ask), from_hash(&email, ask));
        let asked = CodeAsked {
            subject: &subject,
            from: &from,
        };
        limit_codes(ChallengeKind::NewAddress, asked, repos, ask)?;
        let rows = emails_of(person, repos)?;
        let same = rows.iter().find(|row| is_at(row, &email));
        if same.is_some_and(|row| row.signs_in) {
            return Err(ProblemCode::AlreadyThere.into());
        }
        if same.is_none() && rows.len() >= MOST_EMAILS {
            return Err(ProblemCode::TooManyAddresses.into());
        }
        let id = ask.new_id()?;
        let plain = Secret::new(email.as_str().to_owned());
        let root = &ask.secrets.root;
        let sealed = root.seal(Purpose::SignInAddress, "", &plain, ask.random());
        let expires_at = after(ask.now, CODE_LASTS);
        repos.sign_in().add_challenge(&NewChallenge {
            id: Id::clone(&id),
            kind: ChallengeKind::NewAddress,
            subject_hash: subject,
            from_hash: Some(from),
            data: ChallengeData {
                sealed: Some(sealed.map_err(|_| DbFault::TooLarge)?),
                language: Some(language.as_str().to_owned()),
                typed_at: Some(ask.origin.to_owned()),
                person: Some(person.clone()),
                ..ChallengeData::default()
            },
            tries_left: TRIES,
            expires_at,
        })?;
        let effect = NewEffect {
            id: ask.new_id()?,
            once_key: format!("address_code:{id}"),
            lane: format!("challenge:{id}"),
            effect: Effect::SendAddressCode(Id::clone(&id)),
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

fn is_at(row: &ContactRow, email: &Email) -> bool {
    matches!(&row.reach, Reach::Email(own) if own == email)
}

impl Command for FinishMyEmail {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "finish_my_email",
        path: "/api/v1/auth/emails/finish",
        title: "Prove an email address of mine",
        description: "Adds the address that the code was sent to. From then on it signs the person in. One that signs someone else in here is refused.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    /// Its challenge does not exist, because a real one is made for one person.
    fn example() -> Self {
        Self {
            challenge_id: Id::example(1),
            code: "0123 4567".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        ask.check_not_held_back()?;
        let person = ask.person()?;
        let challenge = repos
            .sign_in()
            .challenge(ChallengeKind::NewAddress, &self.challenge_id)?
            .filter(|row| row.data.person.as_ref() == Some(person))
            .ok_or(ProblemCode::CodeOver)?;
        let root = &ask.secrets.root;
        match check_code(
            &code(root, &challenge.id),
            &self.code,
            challenge.facts,
            ask.now,
        ) {
            CodeCheck::Over => return Err(ProblemCode::CodeOver.into()),
            CodeCheck::Wrong => {
                repos.sign_in().spend_try(&challenge.id)?;
                return Err(Stop::RefusedAndNoted(ProblemCode::WrongCode.into()));
            }
            CodeCheck::Right => repos.sign_in().use_up(&challenge.id, ask.now)?,
        }
        let email = address(root, challenge.data.sealed.as_deref())?;
        add(&email, person, repos, ask)?;
        note(person, repos, ask)
    }
}

fn add(email: &Email, person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let holder = repos.people().who_signs_in(email)?;
    if holder.is_some_and(|holder| holder != *person) {
        return Err(ProblemCode::AddressTaken.into());
    }
    let rows = emails_of(person, repos)?;
    tell_main(&rows, (person, Notice::OwnEmailAdded), repos, ask)?;
    repos.consents().arrived(email)?;
    if rows.iter().any(|row| is_at(row, email)) {
        repos.people().confirm_email(person, email, ask.now)?;
    } else {
        repos.people().add_email(&NewEmail {
            id: ask.new_id()?,
            person: person.clone(),
            email: email.clone(),
            signs_in: SignsIn::Yes,
            verified_at: Some(ask.now),
        })?;
    }
    Ok(())
}

impl Command for MakeMyMainEmail {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "make_my_main_email",
        path: "/api/v1/auth/emails/make-main",
        title: "Choose where the studio writes to me",
        description: "Messages to the person who asks go to this address of theirs from now on. It has to be proven.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            contact_point_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        ask.check_not_held_back()?;
        let person = ask.person()?;
        let rows = emails_of(person, repos)?;
        let row = own(&self.contact_point_id, &rows)?;
        if !row.signs_in {
            return Err(ProblemCode::WrongMoment.into());
        }
        if !row.is_main {
            tell_main(&rows, (person, Notice::OwnMainEmailChanged), repos, ask)?;
            repos.directory().make_main(person, &row)?;
        }
        note(person, repos, ask)
    }
}

impl Command for RemoveMyEmail {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_my_email",
        path: "/api/v1/auth/emails/remove",
        title: "Remove an email address of mine",
        description: "The address no longer signs the person in, and nothing is sent there. The last one that signs them in stays.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            contact_point_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        ask.check_not_held_back()?;
        let person = ask.person()?;
        let rows = emails_of(person, repos)?;
        let row = own(&self.contact_point_id, &rows)?;
        if !rows
            .iter()
            .any(|other| other.signs_in && other.id != row.id)
        {
            return Err(ProblemCode::InUse.into());
        }
        if let Reach::Email(address) = &row.reach {
            tell_at(address, (person, Notice::OwnEmailRemoved), repos, ask)?;
        }
        repos.directory().remove_contact(person, &row)?;
        note(person, repos, ask)
    }
}

impl Command for RemoveMyService {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_my_service",
        path: "/api/v1/auth/services/remove",
        title: "Stop signing in with another service",
        description: "An account at that service no longer signs the person in. A code to their email address always does.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            provider: Provider::Google,
        }
    }

    fn needs(&self) -> Need {
        Need::Fresh(Box::new(Need::SignedIn))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        if repos.outside().remove_identities(person, self.provider)? == 0 {
            return Err(ProblemCode::NotFound.into());
        }
        ways_changed(repos, ask, person, Notice::ServiceRemoved)?;
        Ok(Done {})
    }
}

impl Command for SignOutElsewhere {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "sign_out_elsewhere",
        path: "/api/v1/auth/sessions/end-others",
        title: "Sign out everywhere else",
        description: "Ends every sign-in of the person who asks but this one, also on the studio's websites. Programs that act for them stay.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        end_all(ask.person()?, repos, ask)?;
        Ok(Done {})
    }
}
