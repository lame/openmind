//! Emails about a class that needs someone else: to those who could give it, to managers, and to
//! whoever asked.

use jiff::Timestamp;
use openmind_core::id::{Id, Person, Substitution};
use openmind_core::substitute::SubstituteState;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect, SubstituteNews};
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::schedule::SessionRow;
use openmind_ports::repos::substitutes::SubstitutionRow;

use super::dates::moment;
use super::letters::{Header, sentence};
use super::sending::recipient;
use super::visit::{copy_in, full_name};
use crate::action::{Ask, Stop};
use crate::jobs::fault;
use crate::substitutes::{free, managers};
use crate::texts::planning::Beside;

/// Plans one email. Only a studio that is live writes to anyone.
pub(crate) fn tell(
    person: &Id<Person>,
    (row, news): (&SubstitutionRow, SubstituteNews),
    session: &SessionRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let Some(merchant) = super::live_merchant(session, repos)? else {
        return Ok(());
    };
    let effect = NewEffect {
        id: ask.new_id()?,
        once_key: format!(
            "tell_of_substitute:{}:{}:{news:?}:{person}",
            row.id, row.version
        ),
        lane: format!("person:{person}"),
        effect: Effect::TellOfSubstitute {
            person: person.clone(),
            substitution: row.id.clone(),
            news,
        },
        merchant: Some(merchant),
        run_after: ask.now,
        // Whoever said yes wants to know that a class is cancelled, also when it has begun.
        give_up_at: session.slot.ends_at.max(row.starts_at),
    };
    Ok(repos.effects().add(&effect, ask.now)?)
}

/// Whether it is still so, and still their business.
pub(crate) fn is_so(
    person: &Id<Person>,
    (row, news): (&SubstitutionRow, SubstituteNews),
    session: &SessionRow,
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<bool, Stop> {
    use SubstituteNews as N;
    use SubstituteState as S;
    let is_theirs = row.taken_by.as_ref() == Some(person);
    let expected = match news {
        N::NotNeeded => return Ok(!is_theirs),
        N::Asked | N::NobodyYet => S::Open,
        N::Waiting => S::Waiting,
        N::Yours | N::Found => S::Found,
    };
    if now >= row.starts_at || row.state != expected {
        return Ok(false);
    }
    Ok(match news {
        N::Asked => free(row, session, repos, now)?.contains(person),
        N::NobodyYet | N::Waiting => managers(&session.studio, repos)?.contains(person),
        N::Yours => is_theirs,
        N::Found | N::NotNeeded => !is_theirs,
    })
}

/// What an effect of this kind is about.
pub(crate) type About<'a> = (&'a Id<Substitution>, SubstituteNews);

/// The email. `None` if it is no longer so.
pub(crate) fn letter(
    repos: &dyn Repos,
    person: &Id<Person>,
    (substitution, news): About<'_>,
    beside: &Beside<'_>,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let now = beside.now;
    let Some(row) = repos.substitutes().substitution(substitution)? else {
        return Ok(None);
    };
    let session = repos.schedule().session(&row.session)?;
    let (Some(session), Some(recipient)) = (session, recipient(person, repos)?) else {
        return Ok(None);
    };
    let is_live = super::live_merchant(&session, repos)
        .map_err(fault)?
        .is_some();
    if !is_live || !is_so(person, (&row, news), &session, repos, now).map_err(fault)? {
        return Ok(None);
    }
    let header = recipient.header(now);
    let Some(facts) = facts(&row, &session, &header, repos)? else {
        return Ok(None);
    };
    if news == SubstituteNews::Asked {
        beside.text_of_substitute(&row, &session, &recipient.person, repos)?;
    }
    let (subject, parts) = words(news, &facts, &header);
    let letter = header.letter(subject, &parts);
    Ok(Some(recipient.message(letter, None)))
}

pub(crate) struct Facts {
    pub what: String,
    pub when: String,
    studio: String,
    /// Who cannot give it.
    instructor: Option<String>,
    taker: Option<String>,
    has_note: bool,
}

fn name(
    person: Option<&Id<Person>>,
    header: &Header<'_>,
    repos: &dyn Repos,
) -> Result<Option<String>, DbFault> {
    let name = person.map(|person| repos.people().name(person));
    let name = name.transpose()?.flatten();
    Ok(name.map(|name| full_name(&name, header.locale)))
}

pub(crate) fn facts(
    row: &SubstitutionRow,
    session: &SessionRow,
    header: &Header<'_>,
    repos: &dyn Repos,
) -> Result<Option<Facts>, DbFault> {
    let mut studios = repos.places().studios()?.into_iter();
    let studio = studios.find(|studio| studio.id == session.studio);
    let mut services = repos.services().all()?.into_iter();
    let service = services.find(|service| service.id == session.service);
    let (Some(studio), Some(service)) = (studio, service) else {
        return Ok(None);
    };
    let copy = copy_in(&service.copy, header.locale, &studio.locale);
    let when = moment(row.starts_at, &studio.time_zone, header.locale);
    let slot = &session.slot;
    let minutes = slot.ends_at.duration_since(slot.starts_at).as_mins();
    Ok(Some(Facts {
        what: copy
            .map(|copy| copy.name.clone())
            .unwrap_or_default()
            .as_typed()
            .to_owned(),
        when: format!("{when}, {minutes} {}", header.say("minutes", "minutos")),
        studio: studio.name,
        instructor: name(row.instructor.as_ref(), header, repos)?,
        taker: name(row.taken_by.as_ref(), header, repos)?,
        has_note: !row.note.is_empty(),
    }))
}

fn heading(news: SubstituteNews, facts: &Facts, header: &Header<'_>) -> String {
    use SubstituteNews as N;
    let (english, spanish) = match news {
        N::Asked => ("Can you give this class?", "¿Puedes dar esta clase?"),
        N::NobodyYet => (
            "Nobody has taken this class yet",
            "Nadie ha tomado esta clase todavía",
        ),
        N::Waiting => ("can give this class", "puede dar esta clase"),
        N::Yours => ("This class is yours now", "Esta clase ahora es tuya"),
        N::Found => ("gives this class", "da esta clase"),
        N::NotNeeded => (
            "You are not needed for this class after all",
            "Al final no haces falta para esta clase",
        ),
    };
    let words = header.say(english, spanish);
    match (news, &facts.taker) {
        (N::Waiting | N::Found, Some(taker)) => format!("{taker} {words}"),
        _ => words,
    }
}

/// What they can do now.
fn what_next(news: SubstituteNews, facts: &Facts, header: &Header<'_>) -> String {
    use SubstituteNews as N;
    let (english, spanish) = match news {
        N::Asked => return asked(facts, header),
        N::NobodyYet => (
            "You can give it to someone in the schedule, or cancel it.",
            "Puedes asignarla a alguien en el horario, o cancelarla.",
        ),
        N::Waiting => (
            "Please agree or say no in Openmind, under Substitutes.",
            "Acepta o rechaza en Openmind, en Sustituciones.",
        ),
        N::Yours => (
            "Thank you! It is in your schedule in Openmind.",
            "¡Gracias! Está en tu horario en Openmind.",
        ),
        N::Found => (
            "The schedule shows it now.",
            "Ya aparece así en el horario.",
        ),
        N::NotNeeded => (
            "Thank you for offering to give it.",
            "Gracias por ofrecerte a darla.",
        ),
    };
    header.say(english, spanish)
}

fn words(news: SubstituteNews, facts: &Facts, header: &Header<'_>) -> (String, Vec<String>) {
    let instead = facts.instructor.as_ref();
    let instead = instead.map(|name| format!("{} {name}", header.say("Instead of", "En lugar de")));
    let class = [
        Some(facts.what.clone()),
        Some(facts.when.clone()),
        Some(facts.studio.clone()),
        instead,
    ];
    let class: Vec<_> = class.into_iter().flatten().collect();
    let heading = heading(news, facts, header);
    let is_question = heading.ends_with('?');
    let colon = if is_question { "" } else { ":" };
    let subject = format!("{heading}{colon} {}, {}", facts.what, facts.when);
    let first = if is_question {
        heading
    } else {
        sentence(&heading)
    };
    let next = what_next(news, facts, header);
    (subject, vec![first, class.join("\n"), next])
}

fn asked(facts: &Facts, header: &Header<'_>) -> String {
    let answer = header.say(
        "Please say yes or no in Openmind, under Substitutes. The first yes counts.",
        "Responde sí o no en Openmind, en Sustituciones. Cuenta el primer sí.",
    );
    if !facts.has_note {
        return answer;
    }
    // It may be about someone's health, so it stays where it was written.
    let note = header.say(
        "There is a note with it.",
        "Hay una nota junto a la solicitud.",
    );
    format!("{note} {answer}")
}
