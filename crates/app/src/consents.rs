//! Who agreed to get marketing email: what people choose themselves, what staff write down, and the
//! way out at the end of each email.

use jiff::Timestamp;
use openmind_contract::consents::{
    Consents, GetPersonConsents, PauseWeMissYou, SetMyConsents, SetPersonConsents, SetWeMissYou,
    StopMarketing,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Actor, ApiScope, Need, Permission};
use openmind_core::consent::{Consent, ConsentState, Evidence, read_stop_token, staff_may_note};
use openmind_core::contact::Email;
use openmind_core::id::{Id, Person};
use openmind_ports::database::DbFault;
use openmind_ports::repos::{DomainEvent, Ending, Repos, Store};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::people::known;

fn read(person: &Id<Person>, repos: &dyn Repos) -> Result<Consents, DbFault> {
    let consent = repos.consents().marketing_email(person)?;
    Ok(Consents {
        marketing_email: consent.map_or(ConsentState::Unknown, |consent| consent.state),
        evidence: consent.map(|consent| consent.evidence),
        at: consent.map(|consent| consent.at),
        comes_back_since: repos.consents().comes_back(person)?,
        no_we_miss_you: None,
    })
}

fn wanted(yes: bool) -> ConsentState {
    if yes {
        ConsentState::Granted
    } else {
        ConsentState::Refused
    }
}

/// The same answer again changes nothing, so the first time stays on record.
pub(crate) fn note(
    person: &Id<Person>,
    (state, evidence): (ConsentState, Evidence),
    (by, at): (&Actor, Timestamp),
    repos: &dyn Repos,
) -> Result<(), DbFault> {
    let now = repos.consents().marketing_email(person)?;
    if now.is_some_and(|now| (now.state, now.evidence) == (state, evidence)) {
        return Ok(());
    }
    let consent = Consent {
        state,
        evidence,
        at,
    };
    repos.consents().set_marketing_email(person, &consent)?;
    let event = DomainEvent::ConsentChanged {
        person: person.clone(),
        state,
        evidence,
    };
    repos.events().add(&event, by, at)
}

/// For everyone whose emails go to the same address: whoever reads it can't tell them apart.
pub(crate) fn stop(
    person: &Id<Person>,
    by: (&Actor, Timestamp),
    repos: &dyn Repos,
) -> Result<(), DbFault> {
    let said = (ConsentState::Refused, Evidence::UnsubscribeLink);
    // The email may be from before their records were joined.
    let person = repos.joining().now_of(person)?;
    for person in repos.consents().same_mailbox(&person)? {
        note(&person, said, by, repos)?;
    }
    Ok(())
}

/// The same for everyone whose emails go to the address, when an email service tells of it. A no
/// that is there already stays as it was said, and so does what was said after it happened.
pub(crate) fn refuse_at(
    address: &Email,
    (evidence, at): (Evidence, Timestamp),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    for person in repos.consents().at_address(address)? {
        let now = repos.consents().marketing_email(&person)?;
        let is_news = now.is_none_or(|now| now.at <= at);
        if is_news && staff_may_note(now.as_ref(), ConsentState::Granted).is_ok() {
            let refused = (ConsentState::Refused, evidence);
            note(&person, refused, (ask.actor, ask.now), repos)?;
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyConsents {}

impl Query for GetMyConsents {
    type Answer = Consents;
    const FACTS: Facts = Facts {
        name: "get_my_consents",
        path: "/api/v1/me/consents",
        title: "What I agreed to",
        description: "Whether the person who asks agreed to get news and offers by email.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Consents, Stop> {
        let person = ask.person()?;
        Ok(Consents {
            no_we_miss_you: Some(repos.auto_emails().is_paused(person)?),
            ..read(person, repos)?
        })
    }
}

impl Command for SetMyConsents {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_my_consents",
        path: "/api/v1/me/consents/set",
        title: "Choose whether I get news by email",
        description: "Says yes or no to news and offers by email, for the person who asks. Emails about their own bookings come either way.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            marketing_email: true,
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let said = (wanted(self.marketing_email), Evidence::Settings);
        note(ask.person()?, said, (ask.actor, ask.now), repos)?;
        Ok(Done {})
    }
}

impl Query for GetPersonConsents {
    type Answer = Consents;
    const FACTS: Facts = Facts {
        name: "get_person_consents",
        path: "/api/v1/people/consents",
        title: "What a client agreed to",
        description: "Whether a person agreed to get news and offers by email, how we know, and since when.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleView)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Consents, Stop> {
        Ok(read(&known(&self.person_id, repos)?.id, repos)?)
    }
}

impl Command for SetPersonConsents {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_person_consents",
        path: "/api/v1/people/consents/set",
        title: "Write down what a client agreed to",
        description: "Notes a yes or no to news and offers by email that a person gave to someone who works here. If they said no themselves, only they can say yes again.",
        from: CalledFrom::OwnPages,
        // A program was not there when they said it.
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
            marketing_email: true,
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleEdit)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = known(&self.person_id, repos)?.id;
        let to = wanted(self.marketing_email);
        let now = repos.consents().marketing_email(&person)?;
        staff_may_note(now.as_ref(), to).map_err(|_| ProblemCode::TheirOwnNo)?;
        // What they chose themselves says more than what staff would write down over it.
        if now.is_none_or(|now| now.state != to) {
            let by = (ask.actor, ask.now);
            note(&person, (to, Evidence::Staff), by, repos)?;
        }
        Ok(Done {})
    }
}

impl Command for StopMarketing {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "stop_marketing",
        path: "/api/v1/marketing-emails/stop",
        title: "Stop news by email",
        description: "Takes back the yes to news and offers by email, with the link at the end of one. It works without signing in, and for everyone whose emails go to the same address.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    /// It is not a real one, because those are made for one person.
    fn example() -> Self {
        Self {
            token: "per_00000000010000000000000000.x".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = read_stop_token(&ask.secrets.root, &self.token);
        let person = person.ok_or(ProblemCode::NotFound)?;
        stop(&person, (ask.actor, ask.now), repos)?;
        Ok(Done {})
    }
}

impl Command for SetWeMissYou {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_we_miss_you",
        path: "/api/v1/me/we-miss-you/set",
        title: "Choose whether I hear from the studio when I stay away",
        description: "Says whether the person who asks wants emails that ask them to come back after a while. Without them, other news still comes.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self { is_wanted: false }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        if self.is_wanted {
            repos.auto_emails().end_pause(person)?;
        } else {
            repos.auto_emails().pause_we_miss_you(person, ask.now)?;
        }
        Ok(Done {})
    }
}

impl Command for PauseWeMissYou {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "pause_we_miss_you",
        path: "/api/v1/marketing-emails/pause",
        title: "No more emails that ask me to come back",
        description: "Stops only the emails that ask someone to come back after a while, with the link at the end of one. It works without signing in and asks for no reason.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    /// It is not a real one, because those are made for one person.
    fn example() -> Self {
        Self {
            token: "per_00000000010000000000000000.x".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = read_stop_token(&ask.secrets.root, &self.token);
        let person = person.ok_or(ProblemCode::NotFound)?;
        // Their record may have gone into another one since the email went out.
        let person = repos.joining().now_of(&person)?;
        for person in repos.consents().same_mailbox(&person)? {
            repos.auto_emails().pause_we_miss_you(&person, ask.now)?;
        }
        Ok(Done {})
    }
}

/// Does what an email program asks by itself when its reader presses "unsubscribe". `false` for a
/// link that is not ours.
pub fn stop_at_once(store: &dyn Store, ask: &Ask<'_>, token: &str) -> Result<bool, DbFault> {
    let Some(person) = read_stop_token(&ask.secrets.root, token) else {
        return Ok(false);
    };
    store.change(&mut |repos| {
        stop(&person, (ask.actor, ask.now), repos)?;
        Ok(Ending::Keep)
    })?;
    Ok(true)
}
