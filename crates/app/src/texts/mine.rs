//! Who wants texts: what people choose in their account, and the STOP they write back.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::texts::{MyTexts, SetMyTexts};
use openmind_core::access::{Actor, Need};
use openmind_core::business::Business;
use openmind_core::consent::{Consent, ConsentState, Evidence};
use openmind_core::contact::Phone;
use openmind_core::id::{Id, Merchant, Person};
use openmind_core::keys::RootKey;
use openmind_core::texting::{read_answers_at, says_stop};
use openmind_ports::database::DbFault;
use openmind_ports::repos::directory::{Reach, Written};
use openmind_ports::repos::texts::TextPurpose;
use openmind_ports::repos::{DomainEvent, Ending, Repos, Store};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::accounts::working;
use super::planning::plan_welcome;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::actions::Input;
use crate::form::too_many;
use crate::run::read;

/// Whoever types the number of someone else sends them a first text. That is all they can do, and not
/// often.
pub(crate) const MOST_WELCOMES: u32 = 3;
pub(crate) const WELCOMES_WITHIN: SignedDuration = SignedDuration::from_hours(24);

/// The first merchant that sends texts, if there is one.
fn sender(repos: &dyn Repos) -> Result<Option<Id<Merchant>>, DbFault> {
    for merchant in repos.books().merchants()? {
        // While it changes over, one line that runs here is enough.
        let mut lines = Business::ALL.into_iter();
        let is_live = lines.any(|line| merchant.live(Some(line)).is_some());
        if is_live && working(&merchant.id, repos)?.is_some() {
            return Ok(Some(merchant.id));
        }
    }
    Ok(None)
}

/// Keeps a no. The same one again changes nothing, so the first time stays on record.
fn note(
    person: &Id<Person>,
    purpose: TextPurpose,
    (state, evidence): (ConsentState, Evidence),
    repos: &dyn Repos,
    (actor, at): (&Actor, Timestamp),
) -> Result<(), DbFault> {
    let now = repos.texts().text_consent(person, purpose)?;
    if now.is_some_and(|now| (now.state, now.evidence) == (state, evidence)) {
        return Ok(());
    }
    keep(person, purpose, (state, evidence), repos, (actor, at))
}

fn keep(
    person: &Id<Person>,
    purpose: TextPurpose,
    (state, evidence): (ConsentState, Evidence),
    repos: &dyn Repos,
    (actor, at): (&Actor, Timestamp),
) -> Result<(), DbFault> {
    let consent = Consent {
        state,
        evidence,
        at,
    };
    repos.texts().set_text_consent(person, purpose, &consent)?;
    let event = DomainEvent::TextConsentChanged {
        person: person.clone(),
        purpose,
        state,
        evidence,
    };
    repos.events().add(&event, actor, at)
}

/// For everyone at this number: whoever holds the phone can't tell them apart. It counts for texts
/// about bookings and for news and offers.
pub(crate) fn stop(
    phone: &Phone,
    repos: &dyn Repos,
    by: (&Actor, Timestamp),
) -> Result<(), DbFault> {
    let said = (ConsentState::Refused, Evidence::UnsubscribeLink);
    for person in repos.texts().at_phone(phone)? {
        for purpose in [TextPurpose::Service, TextPurpose::Marketing] {
            note(&person, purpose, said, repos, by)?;
        }
    }
    Ok(())
}

/// The yes to texts about bookings, if there is one.
pub(super) fn yes(person: &Id<Person>, repos: &dyn Repos) -> Result<Option<Consent>, DbFault> {
    let said = repos.texts().text_consent(person, TextPurpose::Service)?;
    Ok(said.filter(|said| said.state == ConsentState::Granted))
}

pub(crate) fn wants(person: &Id<Person>, repos: &dyn Repos) -> Result<bool, DbFault> {
    Ok(yes(person, repos)?.is_some())
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetMyTexts {}

impl Query for GetMyTexts {
    type Answer = MyTexts;
    const FACTS: Facts = Facts {
        name: "get_my_texts",
        path: "/api/v1/me/texts",
        title: "Whether I get texts",
        description: "Whether the studio sends texts, whether the person who asks wants them, and to which number.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MyTexts, Stop> {
        let person = ask.person()?;
        let said = repos.texts().text_consent(person, TextPurpose::Service)?;
        let phone = repos.texts().phone(person)?;
        Ok(MyTexts {
            offered: sender(repos)?.is_some(),
            phone: phone.map(|phone| phone.as_str().to_owned()),
            wanted: said.is_some_and(|said| said.state == ConsentState::Granted),
            stopped: said.is_some_and(|said| said.evidence == Evidence::UnsubscribeLink),
        })
    }
}

/// Their main number is this one from now on.
fn keep_phone(
    person: &Id<Person>,
    phone: Phone,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let reach = Reach::Phone(phone);
    let find = || -> Result<_, DbFault> {
        let mut own = repos.directory().contacts(person)?.into_iter();
        Ok(own.find(|row| row.reach == reach))
    };
    if find()?.is_none() {
        repos
            .directory()
            .add_contact(person, &ask.new_id()?, &reach, Written::Later)?;
    }
    if let Some(row) = find()?.filter(|row| !row.is_main) {
        repos.directory().make_main(person, &row)?;
    }
    let person = person.clone();
    let event = DomainEvent::ContactsChanged { person };
    repos.events().add(&event, ask.actor, ask.now)
}

/// The number they typed. `None` if it is to stay.
fn typed(wanted: &SetMyTexts) -> Result<Option<Phone>, Stop> {
    let Some(typed) = wanted.phone.as_deref().map(str::trim) else {
        return Ok(None);
    };
    if typed.is_empty() {
        return Err(Refusal::fields(&[("phone", FieldCode::Missing)]).into());
    }
    let phone = typed.parse().map_err(|_| Refusal::wrong("phone"))?;
    Ok(Some(phone))
}

fn turn_on(
    typed: Option<Phone>,
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let merchant = sender(repos)?.ok_or(ProblemCode::NotFound)?;
    let before = repos.texts().phone(person)?;
    let phone = typed.or_else(|| before.clone());
    let phone = phone.ok_or_else(|| Refusal::fields(&[("phone", FieldCode::Missing)]))?;
    let is_same = before.as_ref() == Some(&phone);
    if is_same && wants(person, repos)? {
        return Ok(());
    }
    let since = ask.now.checked_sub(WELCOMES_WITHIN).unwrap_or(ask.now);
    if repos.texts().welcomes_since(person, since)? >= MOST_WELCOMES {
        return Err(too_many(WELCOMES_WITHIN));
    }
    if !is_same {
        keep_phone(person, phone, repos, ask)?;
    }
    // A yes for another number is a new one.
    let said = (ConsentState::Granted, Evidence::Settings);
    let by = (ask.actor, ask.now);
    keep(person, TextPurpose::Service, said, repos, by)?;
    if let Some(yes) = yes(person, repos)? {
        plan_welcome(person, &merchant, yes.at, (repos, ask))?;
    }
    Ok(())
}

impl Command for SetMyTexts {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_my_texts",
        path: "/api/v1/me/texts/set",
        title: "Choose whether I get texts",
        description: "Says yes or no to texts about what the person who asks booked or gives, such as reminders. Emails come either way. A first text says that they come and how to end them.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            wanted: true,
            phone: Some("+13055550123".to_owned()),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = ask.person()?;
        if self.wanted {
            turn_on(typed(self)?, person, repos, ask)?;
        } else if self.phone.is_some() {
            // It would be lost without a word.
            return Err(Refusal::wrong("phone").into());
        } else if wants(person, repos)? {
            let said = (ConsentState::Refused, Evidence::Settings);
            let by = (ask.actor, ask.now);
            note(person, TextPurpose::Service, said, repos, by)?;
        }
        Ok(Done {})
    }
}

/// What Twilio brings when someone answers a text.
#[derive(Deserialize)]
struct Answered {
    #[serde(rename = "From")]
    from: String,
    #[serde(rename = "Body", default)]
    body: String,
    /// Twilio's own reading of it, where it is set up to give one.
    #[serde(rename = "OptOutType", default)]
    says: Option<String>,
}

/// What an answer at the address for answers means.
pub(crate) enum TextAnswer {
    /// The address is not ours.
    NotOurs,
    /// Someone said something that is no "no".
    Other,
    /// They said stop, from this number.
    Stop(Phone),
}

pub(crate) fn read_answer(root: &RootKey, name: &str, body: &str) -> TextAnswer {
    if read_answers_at(root, name).is_none() {
        return TextAnswer::NotOurs;
    }
    let answered: Option<Answered> = read(Input::Pairs(body)).ok();
    let Some(answered) = answered else {
        return TextAnswer::Other;
    };
    let is_no = answered.says.as_deref() == Some("STOP") || says_stop(&answered.body);
    let phone: Option<Phone> = answered.from.parse().ok();
    match phone.filter(|_| is_no) {
        Some(phone) => TextAnswer::Stop(phone),
        None => TextAnswer::Other,
    }
}

/// Hears what someone answered to a text. Nothing of it is kept but a no. `false` for an address that
/// is not ours.
pub fn hear_answer(
    store: &dyn Store,
    ask: &Ask<'_>,
    (name, body): (&str, &str),
) -> Result<bool, DbFault> {
    match read_answer(&ask.secrets.root, name, body) {
        TextAnswer::NotOurs => Ok(false),
        TextAnswer::Other => Ok(true),
        TextAnswer::Stop(phone) => {
            store.change(&mut |repos| {
                stop(&phone, repos, (ask.actor, ask.now))?;
                Ok(Ending::Keep)
            })?;
            Ok(true)
        }
    }
}
