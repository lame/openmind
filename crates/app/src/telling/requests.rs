//! Emails about requests for a private session: to whoever can answer one, and to the client once
//! there is an answer.

use jiff::Timestamp;
use openmind_contract::problem::ProblemCode;
use openmind_core::appointment::request::RequestState;
use openmind_core::id::{AppointmentRequest, Id, Person};
use openmind_core::merchant::MerchantState;
use openmind_core::sign_in::after;
use openmind_core::telling::HELPS_FOR;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::requests::RequestRow;

use super::dates::moment;
use super::letters::{Header, sentence};
use super::sending::{Recipient, recipient};
use super::visit::{copy_in, full_name, instructor_name};
use crate::action::{Ask, Stop};

/// The client hears of an answer, and whoever can give one hears of a question. Once it is agreed,
/// both hear of the booking instead.
fn listeners(row: &RequestRow, repos: &dyn Repos) -> Result<Vec<Id<Person>>, DbFault> {
    match row.state {
        RequestState::Offered | RequestState::Declined => Ok(vec![row.person.clone()]),
        RequestState::Agreed | RequestState::Withdrawn | RequestState::Expired => Ok(vec![]),
        RequestState::New => {
            if let Some(instructor) = &row.instructor {
                return Ok(vec![instructor.clone()]);
            }
            let option = repos.appointments().option(&row.option)?;
            let staff = option.map(|option| option.staff).unwrap_or_default();
            Ok(staff.into_iter().map(|one| one.person_id).collect())
        }
    }
}

pub(crate) fn of_request(row: &RequestRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let rules = repos.places().rules(&row.studio)?;
    let merchant = rules.ok_or(ProblemCode::NotFound)?.merchant;
    for person in listeners(row, repos)? {
        if ask.person().ok() == Some(&person) {
            continue;
        }
        let (request, version) = (row.id.clone(), row.version);
        let effect = NewEffect {
            id: ask.new_id()?,
            once_key: format!("tell_of_request:{request}:{version}:{person}"),
            lane: format!("person:{person}"),
            effect: Effect::TellOfRequest {
                person,
                request,
                version,
            },
            merchant: Some(merchant.clone()),
            run_after: ask.now,
            give_up_at: after(ask.now, HELPS_FOR),
        };
        repos.effects().add(&effect, ask.now)?;
    }
    Ok(())
}

/// What an effect of this kind is about.
pub(crate) type About<'a> = (&'a Id<AppointmentRequest>, u32);

/// The email. `None` if the request has moved on by now.
pub(crate) fn letter(
    repos: &dyn Repos,
    person: &Id<Person>,
    (request, version): About<'_>,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let row = repos.requests().request(request)?;
    let row = row.filter(|row| row.version == version && now < row.expires_at || is_no(row));
    let (Some(row), Some(recipient)) = (row, recipient(person, repos)?) else {
        return Ok(None);
    };
    let Some(facts) = facts(&row, &recipient, repos)? else {
        return Ok(None);
    };
    let letter = words(&row, &facts, &recipient.header(now));
    Ok(letter.map(|(subject, parts)| {
        let letter = recipient.header(now).letter(subject, &parts);
        recipient.message(letter, None)
    }))
}

/// A no stays true after the day by which it had to be answered.
fn is_no(row: &RequestRow) -> bool {
    row.state == RequestState::Declined
}

/// What the words need to know.
struct Facts {
    what: String,
    /// Who asks.
    client: String,
    /// The times they would like, or the one that is offered.
    times: Vec<String>,
    with: Option<String>,
    until: String,
    /// The one who reads it is not the one who comes.
    for_other: bool,
}

/// `None` if the studio is not live any more, or no longer offers this.
fn facts(row: &RequestRow, to: &Recipient, repos: &dyn Repos) -> Result<Option<Facts>, DbFault> {
    let mut studios = repos.places().studios()?.into_iter();
    let studio = studios.find(|studio| studio.id == row.studio);
    let option = repos.appointments().option(&row.option)?;
    let rules = repos.places().rules(&row.studio)?;
    let mut merchants = repos.books().merchants()?.into_iter();
    let is_live = merchants.any(|merchant| {
        merchant.state == MerchantState::Live
            && rules
                .as_ref()
                .is_some_and(|rules| rules.merchant == merchant.id)
    });
    let client = repos.people().name(&row.person)?;
    let (Some(studio), Some(option), Some(client), true) = (studio, option, client, is_live) else {
        return Ok(None);
    };
    let locales = (&to.locale, &studio.locale);
    let mut services = repos.services().all()?.into_iter();
    let service = services.find(|service| service.id == option.service);
    let service = service
        .and_then(|row| copy_in(&row.copy, locales.0, locales.1).map(|copy| copy.name.clone()));
    let name = copy_in(&option.copy, locales.0, locales.1).map(|copy| copy.name.clone());
    let names: Vec<_> = service.into_iter().chain(name).collect();
    let offer = row.offer.as_ref();
    let times = match offer {
        Some(offer) => vec![offer.starts_at],
        None => row.times.clone(),
    };
    let say = |at| moment(at, &studio.time_zone, &to.locale);
    let with = match offer {
        Some(offer) => instructor_name(&offer.instructor, locales, repos)?,
        None => None,
    };
    Ok(Some(Facts {
        what: names.join(", "),
        client: full_name(&client),
        times: times.into_iter().map(say).collect(),
        with,
        until: say(row.expires_at),
        for_other: row.person != to.person,
    }))
}

fn words(row: &RequestRow, facts: &Facts, header: &Header<'_>) -> Option<(String, Vec<String>)> {
    match row.state {
        RequestState::New => Some(asked(row, facts, header)),
        RequestState::Offered => Some(offered(row, facts, header)),
        RequestState::Declined => Some(declined(row, facts, header)),
        RequestState::Agreed | RequestState::Withdrawn | RequestState::Expired => None,
    }
}

fn asked(row: &RequestRow, facts: &Facts, header: &Header<'_>) -> (String, Vec<String>) {
    let asks = header.say("asks for a private session", "pide una sesión privada");
    let subject = format!("{} {asks}", facts.client);
    let times = header.say("Times that suit them:", "Horas que le convienen:");
    let mut parts = vec![
        format!("{subject}: {}", facts.what),
        format!("{times}\n{}", facts.times.join("\n")),
    ];
    if !row.message.is_empty() {
        // What they wrote may be about their health, so it stays where they wrote it.
        parts.push(header.say("They also wrote a message.", "También escribió un mensaje."));
    }
    let answer = header.say(
        "Please answer in Openmind by",
        "Responde en Openmind antes del",
    );
    parts.push(sentence(&format!("{answer} {}", facts.until)));
    (subject, parts)
}

/// Who it is for, if someone else reads it, and what the studio wrote.
fn around(
    row: &RequestRow,
    facts: &Facts,
    header: &Header<'_>,
) -> (Option<String>, Option<String>) {
    let who = facts
        .for_other
        .then(|| format!("{} {}", header.say("For", "Para"), facts.client));
    (who, Some(row.note.clone()).filter(|note| !note.is_empty()))
}

fn offered(row: &RequestRow, facts: &Facts, header: &Header<'_>) -> (String, Vec<String>) {
    let time = facts.times.join("\n");
    let offer = header.say("We can offer you this time", "Te podemos ofrecer esta hora");
    let with = facts.with.as_ref();
    let with = with.map(|with| format!("{} {with}", header.say("With", "Con")));
    let (who, note) = around(row, facts, header);
    let lines = [Some(facts.what.clone()), who, Some(time.clone()), with];
    let lines: Vec<_> = lines.into_iter().flatten().collect();
    let mut parts = vec![format!("{offer}:"), lines.join("\n")];
    parts.extend(note);
    let kept = header.say("It is kept for you until", "La guardamos para ti hasta el");
    let take = header.say("Say yes in your account.", "Acéptala en tu cuenta.");
    let kept = sentence(&format!("{kept} {}", facts.until));
    parts.push(format!("{kept} {take}"));
    (format!("{offer}: {time}"), parts)
}

fn declined(row: &RequestRow, facts: &Facts, header: &Header<'_>) -> (String, Vec<String>) {
    let no = header.say(
        "We have no time for your request",
        "No tenemos hora para lo que pediste",
    );
    let (who, note) = around(row, facts, header);
    let lines: Vec<_> = [Some(facts.what.clone()), who]
        .into_iter()
        .flatten()
        .collect();
    let mut parts = vec![format!("{no}:"), lines.join("\n")];
    parts.extend(note);
    parts.push(header.say(
        "You can ask for another time in your account.",
        "Puedes pedir otra hora en tu cuenta.",
    ));
    (format!("{no}: {}", facts.what), parts)
}
