//! The emails about webinars and meetings.

use jiff::{SignedDuration, Timestamp};
use openmind_contract::online::{LiveCopy, LiveTotals};
use openmind_core::contact::Email;
use openmind_core::id::{Id, LiveEvent, LiveGuest, Person};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::locale::Locale;
use openmind_core::online::{ClaimState, LinkOf, LiveKind, LiveLetter};
use openmind_core::sign_in::after;
use openmind_core::zone::Zone;
use openmind_ports::database::DbFault;
use openmind_ports::effects::LiveMail;
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::online::{LiveEventRow, LiveGuestRow};
use openmind_ports::repos::{Company, Repos};

use super::rooms::{came, totals};
use super::{address, gifts, runs_it, studio_of};
use crate::telling::calendar::{self, Entry};
use crate::telling::dates::{city, moment};
use crate::telling::letters::{Header, sentence};
use crate::telling::sending::recipient;
use crate::telling::visit::copy_in;
use crate::words::{Letter, language};

/// Later than this, nobody wants to hear that it went well.
const OLD_NEWS: SignedDuration = SignedDuration::from_hours(3 * 24);

/// What an email about one of these is made of.
struct About<'a> {
    event: &'a LiveEventRow,
    company: &'a Company,
    zone: Zone,
}

impl About<'_> {
    fn copy(&self, reads: &Locale) -> Option<&LiveCopy> {
        copy_in(&self.event.copy, reads, &self.company.default_locale)
    }

    fn title(&self, reads: &Locale) -> String {
        self.copy(reads)
            .map(|copy| copy.title.clone())
            .unwrap_or_default()
            .as_typed()
            .to_owned()
    }

    /// "Thursday, January 28 at 7:00 PM (New York time)".
    fn when(&self, header: &Header<'_>) -> String {
        let at = moment(self.event.times.starts_at, &self.zone, header.locale);
        let city = city(&self.zone);
        let place = header.say(&format!("{city} time"), &format!("hora de {city}"));
        format!("{at} ({place})")
    }

    /// Who does not read the language that is spoken learns of it before they come.
    fn spoken(&self, header: &Header<'_>) -> Option<String> {
        let spoken = language(&self.event.language);
        if spoken == language(header.locale) {
            return None;
        }
        Some(match spoken {
            crate::words::Language::English => header.say("It is in English.", "Es en inglés."),
            crate::words::Language::Spanish => header.say("It is in Spanish.", "Es en español."),
        })
    }

    fn header<'h>(&'h self, given_name: &'h str, locale: &'h Locale, now: Timestamp) -> Header<'h> {
        Header {
            given_name,
            company: &self.company.name,
            locale,
            now,
            address: None,
        }
    }
}

type Written = Result<Option<OutgoingMessage>, DbFault>;

/// The message, from what is true now. `None` when it is not wanted any more.
pub(crate) fn write(repos: &dyn Repos, root: &RootKey, now: Timestamp, mail: &LiveMail) -> Written {
    match mail {
        LiveMail::Letter {
            guest,
            letter,
            starts_at,
        } => to_guest(repos, (root, now), guest, (*letter, *starts_at)),
        LiveMail::Note {
            event,
            person,
            starts_at,
            is_over,
        } => note(repos, (root, now), (event, person), (*starts_at, *is_over)),
        LiveMail::Invite {
            event,
            address,
            language,
        } => invite(repos, (root, now), event, (address, language)),
    }
}

fn about<'a>(
    event: &'a LiveEventRow,
    company: &'a Company,
    repos: &dyn Repos,
) -> Result<About<'a>, DbFault> {
    Ok(About {
        zone: studio_of(event, repos)?.time_zone,
        event,
        company,
    })
}

/// Whether this email still tells them something true that helps.
fn is_wanted(event: &LiveEventRow, guest: &LiveGuestRow, letter: LiveLetter, on: OnTime) -> bool {
    use LiveLetter as L;
    let is_off = event.stopped_at.is_some();
    let is_to_come = !is_off && on.starts_at == event.times.starts_at;
    // They asked for these, whatever they said before.
    if matches!(letter, L::Gift | L::NoGift) {
        return true;
    }
    guest.stopped_at.is_none() && is_news(event, letter, (is_to_come, is_off), on)
}

/// The same for a guest who comes.
fn is_news(
    event: &LiveEventRow,
    letter: LiveLetter,
    (is_to_come, is_off): (bool, bool),
    on: OnTime,
) -> bool {
    use LiveLetter as L;
    let OnTime {
        now,
        starts_at,
        midnight,
    } = on;
    match letter {
        L::Gift | L::NoGift => true,
        L::Link => is_to_come && now < event.times.ends_at,
        L::DayBefore => is_to_come && midnight.is_none_or(|midnight| now < midnight),
        L::Moved | L::HourBefore => is_to_come && now < starts_at,
        L::CalledOff => is_off && now < after(starts_at, SignedDuration::from_hours(24)),
        L::ThankYou | L::MissedYou => now < after(event.times.ends_at, OLD_NEWS),
    }
}

#[derive(Clone, Copy)]
struct OnTime {
    now: Timestamp,
    starts_at: Timestamp,
    /// When its day begins.
    midnight: Option<Timestamp>,
}

fn to_guest(
    repos: &dyn Repos,
    (root, now): (&RootKey, Timestamp),
    guest: &Id<LiveGuest>,
    (letter, starts_at): (LiveLetter, Timestamp),
) -> Written {
    let Some(guest) = repos.live().guest(guest)? else {
        return Ok(None);
    };
    let event = repos.live().event(&guest.event)?;
    let Some((event, company)) = event.zip(repos.company().get()?) else {
        return Ok(None);
    };
    let about = about(&event, &company, repos)?;
    let on = OnTime {
        now,
        starts_at,
        midnight: about.zone.start_of(about.zone.day(starts_at)),
    };
    if !is_wanted(&event, &guest, letter, on) {
        return Ok(None);
    }
    let link = address(&event, LinkOf::Guest(guest.id.clone()), root);
    let header = about.header(&guest.given_name, &guest.language, now);
    let words = words(&about, (&guest, letter, &link), &header, repos)?;
    let goes_in_calendar = matches!(letter, LiveLetter::Link | LiveLetter::Moved);
    let file = goes_in_calendar.then(|| {
        calendar::of(&Entry {
            id: guest.id.as_str(),
            edition: event.version,
            times: (event.times.starts_at, event.times.ends_at),
            what: &about.title(&guest.language),
            link: &link,
            now,
        })
    });
    Ok(Some(OutgoingMessage {
        to: guest.email.clone(),
        subject: words.subject,
        text: words.text,
        calendar: file,
    }))
}

/// How to come in, and how to say that they can't.
fn way_in(link: &str, header: &Header<'_>) -> Vec<String> {
    let own = header.say(
        "This is your own link. It opens 10 minutes before the start, in your browser, with nothing to install:",
        "Este es tu enlace personal. Abre 10 minutos antes de empezar, en tu navegador y sin instalar nada:",
    );
    let not = header.say("If you can't come:", "Si no puedes venir:");
    vec![format!("{own}\n{link}"), format!("{not}\n{link}&stop=1")]
}

/// A yes that someone else may have given for them.
fn said_yes(guest: &LiveGuestRow, header: &Header<'_>) -> Option<String> {
    guest.news.as_ref()?;
    Some(header.say(
        "When you signed up, the box for our news by email was ticked. It counts once you open the link. You can change it at any time.",
        "Al inscribirte se marcó la casilla de nuestras novedades por correo. Cuenta cuando abras el enlace. Puedes cambiarlo cuando quieras.",
    ))
}

fn words(
    about: &About<'_>,
    (guest, letter, link): (&LiveGuestRow, LiveLetter, &str),
    header: &Header<'_>,
    repos: &dyn Repos,
) -> Result<Letter, DbFault> {
    use LiveLetter as L;
    let title = about.title(header.locale);
    let facts = format!("{title}\n{}", about.when(header));
    let to_come = |first: String| {
        let mut parts = vec![first, facts.clone()];
        parts.extend(about.spoken(header));
        parts.extend(way_in(link, header));
        parts
    };
    let (subject, parts) = match letter {
        L::Link => {
            let subject = header.say("Your link:", "Tu enlace:");
            let mut parts = to_come(header.say("You are signed up.", "Ya tienes tu lugar."));
            parts.extend(said_yes(guest, header));
            (format!("{subject} {title}"), parts)
        }
        L::DayBefore => {
            let subject = header.say("Tomorrow:", "Mañana:");
            let first = header.say("See you tomorrow.", "Nos vemos mañana.");
            (format!("{subject} {title}"), to_come(first))
        }
        L::HourBefore => {
            let subject = header.say("Starting soon:", "Empieza pronto:");
            let first = header.say(
                "It starts in about an hour.",
                "Empieza en una hora, más o menos.",
            );
            (format!("{subject} {title}"), to_come(first))
        }
        L::Moved => {
            let subject = header.say("New time:", "Nuevo horario:");
            let first = header.say(
                "It has another time now. Your link stays the same.",
                "Cambió de horario. Tu enlace sigue siendo el mismo.",
            );
            (format!("{subject} {title}"), to_come(first))
        }
        L::CalledOff => {
            let subject = header.say("Cancelled:", "Cancelado:");
            let sorry = header.say(
                "We are sorry, this webinar does not take place. You need to do nothing.",
                "Lo sentimos, este webinar no se hará. No tienes que hacer nada.",
            );
            (format!("{subject} {title}"), vec![sorry, facts])
        }
        L::Gift | L::NoGift => of_gift(about, letter, header, repos)?,
        L::ThankYou | L::MissedYou => afterwards(about, (guest, letter, link), header, repos)?,
    };
    Ok(header.letter(subject, &parts))
}

fn gift_name(about: &About<'_>, header: &Header<'_>, repos: &dyn Repos) -> Result<String, DbFault> {
    let names = gifts::name_of(about.event, repos)?;
    let name = copy_in(&names, header.locale, &about.company.default_locale);
    Ok(name.cloned().unwrap_or_default())
}

/// The no is the same for every reason, so it never says who is a client or how long someone stayed.
fn of_gift(
    about: &About<'_>,
    letter: LiveLetter,
    header: &Header<'_>,
    repos: &dyn Repos,
) -> Result<(String, Vec<String>), DbFault> {
    let name = gift_name(about, header, repos)?;
    let ours = &about.event.origin;
    if letter == LiveLetter::Gift {
        let subject = header.say("It is yours:", "Es tuyo:");
        let given = header.say(
            &format!("Thank you for staying with us. This is in your account now: {name}."),
            &format!("Gracias por acompañarnos. Esto ya está en tu cuenta: {name}."),
        );
        let how = header.say(
            "Sign in with this email address to use it:",
            "Entra con este correo electrónico para usarlo:",
        );
        return Ok((
            format!("{subject} {name}"),
            vec![given, format!("{how}\n{ours}")],
        ));
    }
    let gift = about.event.gift.as_ref();
    let minutes = gift.map_or(0, |gift| gift.stays_for.get());
    let only_new = gift.is_some_and(|gift| gift.only_new);
    let mut for_whom = header.say(
        &format!("It is for guests who were in the webinar for at least {minutes} minutes and have not had one before."),
        &format!("Es para quienes estuvieron en el webinar al menos {minutes} minutos y no han recibido uno antes."),
    );
    if only_new {
        for_whom.push(' ');
        for_whom.push_str(&header.say(
            "It is for people who are new here.",
            "Es para personas nuevas aquí.",
        ));
    }
    let subject = header.say("About", "Sobre");
    let sorry = header.say(
        &format!("Thank you for asking for {name}. We could not give it to you this time."),
        &format!("Gracias por pedir {name}. Esta vez no pudimos dártelo."),
    );
    let ask = header.say(
        "If you think it should be yours, reply to this email and tell us.",
        "Si crees que te corresponde, responde a este correo y cuéntanos.",
    );
    Ok((format!("{subject} {name}"), vec![sorry, for_whom, ask]))
}

/// The next morning.
fn afterwards(
    about: &About<'_>,
    (guest, letter, link): (&LiveGuestRow, LiveLetter, &str),
    header: &Header<'_>,
    repos: &dyn Repos,
) -> Result<(String, Vec<String>), DbFault> {
    let title = about.title(header.locale);
    let did_come = letter == LiveLetter::ThankYou;
    let (subject, first) = if did_come {
        (
            header.say("Thank you for coming", "Gracias por venir"),
            header.say(
                &format!("It was good to have you with us for \"{title}\". If a question comes up, reply to this email."),
                &format!("Fue un gusto tenerte en \"{title}\". Si te surge una pregunta, responde a este correo."),
            ),
        )
    } else {
        (
            header.say("We missed you", "Te extrañamos"),
            header.say(
                &format!("You were not there for \"{title}\". We hope all is well, and that you can come next time."),
                &format!("No pudiste estar en \"{title}\". Esperamos que todo esté bien y que puedas venir la próxima vez."),
            ),
        )
    };
    let mut parts = vec![first];
    let copy = about.copy(header.locale);
    if let Some(handout) = copy.and_then(|copy| copy.handout.as_ref()) {
        let read = header.say("To read:", "Para leer:");
        parts.push(format!("{read}\n{}", handout.as_typed()));
    }
    let gift = about.event.gift.as_ref();
    let is_owed = did_come && guest.claim.is_none() && about.event.elsewhere.is_none();
    if let Some(gift) = gift.filter(|_| is_owed) {
        let (name, minutes) = (gift_name(about, header, repos)?, gift.stays_for.get());
        let offer = header.say(
            &format!("Were you there for at least {minutes} minutes? Then this may be yours: {name}. Ask for it here:"),
            &format!("¿Estuviste al menos {minutes} minutos? Entonces esto puede ser tuyo: {name}. Pídelo aquí:"),
        );
        parts.push(format!("{offer}\n{link}"));
    }
    Ok((subject, parts))
}

/// Whether what staff are to hear about it is still so. That someone waits for them never gets old.
fn is_still_true(
    event: &LiveEventRow,
    (starts_at, is_over): (Timestamp, bool),
    repos: &dyn Repos,
    now: Timestamp,
) -> Result<bool, DbFault> {
    if !is_over {
        let is_on = event.stopped_at.is_none() && event.times.starts_at == starts_at;
        return Ok(is_on && now < starts_at);
    }
    let waits = |guest: &LiveGuestRow| {
        guest
            .claim
            .is_some_and(|(state, _)| state == ClaimState::Asked)
    };
    let is_new = now < after(event.times.ends_at, OLD_NEWS);
    Ok(is_new || repos.live().guests(&event.id)?.iter().any(waits))
}

/// What the host reads before the start when there is no room.
fn no_room(event: &LiveEventRow, header: &Header<'_>) -> Option<String> {
    let is_missing = event.room.is_none() && event.elsewhere.is_none();
    is_missing.then(|| {
        header.say(
            "The room could not be made yet. We go on trying. If this link does not let you in half an hour before the start, give it a room at another address, under Webinars and meetings.",
            "La sala todavía no se pudo crear. Seguimos intentando. Si este enlace no te deja entrar media hora antes de empezar, ponle una sala en otra dirección, en Seminarios y reuniones.",
        )
    })
}

/// For whoever runs it. Numbers only, because an email can be read by others.
fn note(
    repos: &dyn Repos,
    (root, now): (&RootKey, Timestamp),
    (event, person): (&Id<LiveEvent>, &Id<Person>),
    (starts_at, is_over): (Timestamp, bool),
) -> Written {
    let event = repos.live().event(event)?;
    let Some((event, company)) = event.zip(repos.company().get()?) else {
        return Ok(None);
    };
    let person = repos.joining().now_of(person)?;
    if !is_still_true(&event, (starts_at, is_over), repos, now)?
        || !runs_it(&person, &event, repos)?
    {
        return Ok(None);
    }
    let Some(to) = recipient(&person, repos)?.filter(|to| to.person == person) else {
        return Ok(None);
    };
    let about = about(&event, &company, repos)?;
    let header = to.header(now);
    let title = about.title(&to.locale);
    let mut parts = vec![format!("{title}\n{}", about.when(&header))];
    let subject = if is_over {
        header.say("How it went:", "Cómo fue:")
    } else {
        let link = address(&event, LinkOf::Host(person), root);
        let own = header.say(
            "This link lets you in as the host. Don't pass it on:",
            "Este enlace te deja entrar como anfitrión. No lo compartas:",
        );
        parts.push(format!("{own}\n{link}"));
        parts.extend(no_room(&event, &header));
        header.say("Coming up:", "Pronto:")
    };
    if event.kind == LiveKind::Webinar {
        let guests = repos.live().guests(&event.id)?;
        parts.insert(1, numbers(&event, &guests, &header));
    }
    let letter = header.letter(format!("{subject} {title}"), &parts);
    Ok(Some(to.message(letter, None)))
}

fn numbers(event: &LiveEventRow, guests: &[LiveGuestRow], header: &Header<'_>) -> String {
    let totals = totals(event, guests);
    let line = |english: &str, spanish: &str, count: u32| {
        format!("{}: {count}", header.say(english, spanish))
    };
    let mut lines = vec![
        line("Signed up", "Inscritos", totals.signed_up),
        line("Can't come", "No pueden venir", totals.cannot_come),
    ];
    if event.counted_at.is_some() {
        let came = totals.came.unwrap_or_else(|| {
            u32::try_from(guests.iter().filter(|one| came(one)).count()).unwrap_or(u32::MAX)
        });
        lines.push(line("Came", "Vinieron", came));
        lines.extend(totals.half_stayed.map(|minutes| {
            header.say(
                &format!("Half of them stayed {minutes} minutes or more"),
                &format!("La mitad se quedó {minutes} minutos o más"),
            )
        }));
        if event.gift.is_some() {
            let given = totals.claims.get(&ClaimState::Given).copied().unwrap_or(0);
            lines.push(line(
                "Got what was promised",
                "Recibieron lo prometido",
                given,
            ));
            lines.extend(undecided(&totals, header));
        }
    }
    lines.join("\n")
}

/// Those who asked for what was promised, where nobody can tell how long they were there.
fn undecided(totals: &LiveTotals, header: &Header<'_>) -> Option<String> {
    let count = totals
        .claims
        .get(&ClaimState::Asked)
        .filter(|count| **count > 0)?;
    Some(header.say(
        &format!("Asked for it, but there is no record of how long they stayed: {count}. The list of guests shows who. Please give it to them yourself, or write to them."),
        &format!("Lo pidieron, pero no hay registro de cuánto se quedaron: {count}. La lista de invitados dice quiénes. Dáselo tú o escríbeles."),
    ))
}

/// To someone whom the host invited. Their name is not known, and their address stands nowhere else.
fn invite(
    repos: &dyn Repos,
    (root, now): (&RootKey, Timestamp),
    event: &Id<LiveEvent>,
    (sealed, language): (&str, &str),
) -> Written {
    let event = repos.live().event(event)?;
    let Some((event, company)) = event.zip(repos.company().get()?) else {
        return Ok(None);
    };
    if event.stopped_at.is_some() || now >= event.times.closes_at() {
        return Ok(None);
    }
    let fault = DbFault::Corrupt {
        column: "effect_json",
    };
    let opened = root
        .open(Purpose::LiveInvite, event.id.as_str(), sealed)
        .ok();
    let to: Option<Email> = opened.and_then(|to| to.reveal().parse().ok());
    let to = to.ok_or(fault)?;
    let locale = language.parse().unwrap_or(company.default_locale.clone());
    let about = about(&event, &company, repos)?;
    let header = about.header("", &locale, now);
    let title = about.title(&locale);
    let host = match &event.host {
        Some(host) => repos.people().name(host)?,
        None => None,
    };
    let host = host.map(|name| format!("{} {}", name.given, name.family));
    let host = host.map_or_else(|| company.name.clone(), |host| host.trim().to_owned());
    let first = header.say(
        &format!("{host} invites you to an online meeting"),
        &format!("{host} te invita a una reunión en línea"),
    );
    let link = address(&event, LinkOf::Invited, root);
    let open = header.say(
        "It opens in your browser, with nothing to install:",
        "Se abre en tu navegador, sin instalar nada:",
    );
    let parts = [
        sentence(&first),
        format!("{title}\n{}", about.when(&header)),
        format!("{open}\n{link}"),
    ];
    let letter = header.letter(title.clone(), &parts);
    Ok(Some(crate::effects::message(to, letter)))
}
