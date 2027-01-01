//! Emails to the owners when their installation needs a person, for one that nobody else watches.
//! The emails may be what is broken, so this never replaces a look from outside.

use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{Id, Person};
use openmind_core::sign_in::after;
use openmind_core::variable::Variable;
use openmind_core::watch::{Told, Trouble, Vigil, troubles};
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::jobs::JobName;

use super::look;
use crate::action::Ask;
use crate::sign_in::may_sign_in;
use crate::team::owners;
use crate::telling::dates::moment;
use crate::telling::letters::Header;
use crate::telling::sending::recipient;

const JOB: JobName = JobName::WatchHealth;
const CALM: SignedDuration = SignedDuration::from_hours(1);
const SOON: SignedDuration = SignedDuration::from_mins(15);
/// By then the next one may come.
const HELPS_FOR: SignedDuration = SignedDuration::from_hours(24);

/// What was told is lost if it can't be read. Then it is told again, which is better than never.
fn vigil(repos: &dyn Repos) -> Result<Vigil, DbFault> {
    let kept = repos.jobs().cursor(JOB)?;
    Ok(kept
        .and_then(|kept| serde_json::from_str(&kept).ok())
        .unwrap_or_default())
}

/// Not where a monitoring tells someone, nor where no email can go out, nor where nothing is real.
fn has_someone_to_tell(repos: &dyn Repos, ask: &Ask<'_>) -> Result<bool, DbFault> {
    let secrets = ask.secrets;
    let sends_email = secrets.variables.get(Variable::EmailFrom).is_some();
    let is_real = !secrets.is_test && !repos.try_out().is_one()?;
    Ok(sends_email && is_real && !secrets.is_monitored)
}

/// Looks how things stand, and plans an email to each owner if they have to hear of it. Answers when
/// to look again.
pub fn watch(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Timestamp, DbFault> {
    let mut vigil = vigil(repos)?;
    let looked = if has_someone_to_tell(repos, ask)? {
        look(repos, ask.now)?
    } else {
        None
    };
    if let Some(looked) = looked {
        if let Some(told) = vigil.unsure()
            && has_arrived(told, repos)?
        {
            vigil.arrived();
        }
        if vigil.look(&troubles(&looked.seen), ask.now).is_some() {
            tell_owners(repos, ask)?;
        }
    } else {
        vigil = Vigil::default();
    }
    let kept = serde_json::to_string(&vigil).map_err(|_| DbFault::TooLarge)?;
    repos.jobs().set_cursor(JOB, &kept, ask.now)?;
    Ok(after(ask.now, if vigil.is_calm() { CALM } else { SOON }))
}

fn once_key(person: &Id<Person>, at: Timestamp) -> String {
    format!("trouble:{person}:{}", at.as_millisecond())
}

/// Whether the email service took it for one of the owners.
fn has_arrived(told: &Told, repos: &dyn Repos) -> Result<bool, DbFault> {
    for person in owners(repos)? {
        if repos.effects().is_done(&once_key(&person, told.at))? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn tell_owners(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    for person in owners(repos)? {
        if !may_sign_in(&person, repos)? {
            continue;
        }
        let effect = NewEffect {
            id: ask.new_id()?,
            once_key: once_key(&person, ask.now),
            lane: format!("trouble:{person}"),
            effect: Effect::TellOfTrouble {
                person,
                at: ask.now,
            },
            merchant: None,
            run_after: ask.now,
            give_up_at: after(ask.now, HELPS_FOR),
        };
        repos.effects().add(&effect, ask.now)?;
    }
    Ok(())
}

/// `None` if something else was told since, or if a restore put another time in its place.
pub fn letter(
    repos: &dyn Repos,
    person: &Id<Person>,
    at: Timestamp,
    now: Timestamp,
) -> Result<Option<OutgoingMessage>, DbFault> {
    let told = vigil(repos)?.last.filter(|told| told.at == at);
    let to = recipient(person, repos)?.filter(|to| to.person == *person);
    let Some((told, to)) = told.zip(to) else {
        return Ok(None);
    };
    let zone = repos.company().time_zone()?;
    let since = moment(told.since, &zone, &to.locale);
    let header = to.header(now);
    let (subject, parts) = if told.is_over {
        over(&told, &since, &header)
    } else {
        trouble(&told, &since, &header)
    };
    let subject = format!("{}: {subject}", to.company);
    let letter = header.letter(subject, &parts);
    Ok(Some(to.message(letter, None)))
}

fn trouble(told: &Told, since: &str, header: &Header<'_>) -> (String, Vec<String>) {
    let company = header.company;
    let first = header.say(
        &format!("Something in Openmind, the system behind {company}, needs you. It began by {since}."),
        &format!("Algo en Openmind, el sistema de {company}, te necesita. Empezó a más tardar el {since}."),
    );
    let each = told.troubles.iter().map(|one| {
        let (english, spanish) = what_to_do(*one);
        header.say(english, spanish)
    });
    let last = header.say(
        "How it stands now is in Openmind under Settings, System health. You get one email when all is well again, and another only if something else breaks. Never more than one a day.",
        "Cómo está ahora se ve en Openmind, en Ajustes, Estado del sistema. Recibes un correo cuando todo vuelva a estar bien, y otro solo si falla algo más. Nunca más de uno al día.",
    );
    let parts = std::iter::once(first).chain(each).chain([last]);
    let subject = header.say("Openmind needs you", "Openmind te necesita");
    (subject, parts.collect())
}

fn over(told: &Told, since: &str, header: &Header<'_>) -> (String, Vec<String>) {
    if told.troubles.contains(&Trouble::SendingFailed) {
        // They count for a day only, so nobody may have done anything about them.
        let part = header.say(
            &format!("Since we wrote to you on {since}, nothing more went wrong. But messages, payments or changes that were given up then are not tried again, and what waited for you still does. If you have not looked yet, open Settings, Connected apps and Settings, Payments."),
            &format!("Desde que te escribimos el {since}, no falló nada más. Pero los mensajes, pagos o cambios que se abandonaron entonces no se intentan de nuevo, y lo que te esperaba sigue esperando. Si todavía no lo has visto, abre Ajustes, Apps conectadas y Ajustes, Pagos."),
        );
        return (
            header.say("nothing more went wrong", "no falló nada más"),
            vec![part],
        );
    }
    let part = header.say(
        &format!("What we wrote about on {since} is over. Openmind works as it should again."),
        &format!("Ya pasó lo que te escribimos el {since}. Openmind vuelve a funcionar como debe."),
    );
    (
        header.say("all is well again", "todo vuelve a estar bien"),
        vec![part],
    )
}

/// What is wrong, and what an owner can do. The page says it with fewer words, because the facts
/// stand beside it there.
fn what_to_do(trouble: Trouble) -> (&'static str, &'static str) {
    match trouble {
        Trouble::BackupOld => (
            "There is no good backup from last night. Open Settings, Backups and make one now. If that fails too, look whether the storage (R2) at Cloudflare still works.",
            "No hay una copia de seguridad buena de anoche. Abre Ajustes, Copias de seguridad y haz una ahora. Si también falla, mira si el almacenamiento (R2) en Cloudflare todavía funciona.",
        ),
        Trouble::WorkLate => (
            "Work that runs by itself is late, such as reminders and bills. Look at Cloudflare whether Openmind is within the limits of your plan.",
            "El trabajo que corre solo va con retraso, como los recordatorios y las cuentas. Mira en Cloudflare si Openmind está dentro de los límites de tu plan.",
        ),
        Trouble::WorkFails => (
            "Work that runs by itself keeps failing, such as reminders, bills or backups. It is tried again by itself. Send the names under System health to whoever looks after Openmind for you.",
            "El trabajo que corre solo falla una y otra vez, como los recordatorios, las cuentas o las copias. Se intenta de nuevo sin que hagas nada. Manda los nombres que ves en Estado del sistema a quien te cuida Openmind.",
        ),
        Trouble::SendingStuck => (
            "Messages, payments or changes at another service do not get through. Open Settings, Connected apps and Settings, Payments to see which service does not answer.",
            "Hay mensajes, pagos o cambios en otro servicio que no llegan. Abre Ajustes, Apps conectadas y Ajustes, Pagos para ver qué servicio no responde.",
        ),
        Trouble::SendingFailed => (
            "Messages, payments or changes at another service were given up, or wait for you to decide. Open Settings, Connected apps and Settings, Payments to see what needs you.",
            "Se abandonaron mensajes, pagos o cambios en otro servicio, o esperan a que decidas. Abre Ajustes, Apps conectadas y Ajustes, Pagos para ver qué te necesita.",
        ),
        Trouble::DatabaseFills => (
            "The database is getting full. Nothing stops yet. Tell whoever looks after Openmind for you, so that there is time to make room.",
            "La base de datos se está llenando. Todavía no se detiene nada. Avisa a quien te cuida Openmind, para que haya tiempo de hacer espacio.",
        ),
        Trouble::WorkHeld => (
            "A backup was put back, and since then reminders, bills and older messages wait until someone says what becomes of them. Whoever put it back runs `npx openmind-host held` and chooses.",
            "Se restauró una copia de seguridad, y desde entonces los recordatorios, las cuentas y los mensajes de antes esperan a que alguien decida. Quien la restauró usa `npx openmind-host held` y elige.",
        ),
        Trouble::LedgerLate => (
            "Changes do not reach the copy that is kept with another company. Nothing is lost, and bookings go on: the changes wait here and are sent as soon as that company answers. If this lasts, tell whoever looks after Openmind for you. Most often its key there has run out.",
            "Los cambios no llegan a la copia que se guarda en otra empresa. No se pierde nada y las reservas siguen: los cambios esperan aquí y se envían en cuanto esa empresa responda. Si dura, avisa a quien te cuida Openmind. Lo más común es que su clave allí ya no sirva.",
        ),
        Trouble::LedgerCopyLate => (
            "The copy that is kept with another company gets every change, but no new full copy of everything. If it never had one, nothing could be brought back from there yet. Look first whether the nightly backups go well, and then tell whoever looks after Openmind for you.",
            "La copia que se guarda en otra empresa recibe todos los cambios, pero ninguna copia completa nueva. Si nunca tuvo una, todavía no se podría recuperar nada desde allí. Mira primero si las copias de seguridad de cada noche van bien, y luego avisa a quien te cuida Openmind.",
        ),
        Trouble::LedgerUnproven => (
            "The weekly check of the copy that is kept with another company did not end well, has not ended for two weeks, or what it replaced could not be cleared. Or an uploaded file, such as a picture, could not be copied or is gone. Bookings go on and the backups here are not touched, but don't count on that copy until this is looked at. Nothing is deleted there meanwhile. Tell whoever looks after Openmind for you. `npx openmind-host doctor` says what to do.",
            "La comprobación semanal de la copia que se guarda en otra empresa no terminó bien, lleva dos semanas sin terminar, o no se pudo borrar lo que reemplazó. O un archivo subido, como una foto, no se pudo copiar o se perdió. Las reservas siguen y las copias de seguridad de aquí están intactas, pero no cuentes con esa copia hasta que alguien lo revise. Mientras tanto allí no se borra nada. Avisa a quien te cuida Openmind. `npx openmind-host doctor` dice qué hacer.",
        ),
        Trouble::LedgerOff => (
            "Changes are no longer copied to another company, because the settings for it were taken away or can't be right. Until they are, a lost database could only be brought back as it was at the last backup. Tell whoever looks after Openmind for you. `npx openmind-host doctor` says what is missing.",
            "Los cambios ya no se copian a otra empresa, porque los ajustes para ello se quitaron o no pueden ser correctos. Hasta que lo sean, una base de datos perdida solo se podría recuperar como estaba en la última copia de seguridad. Avisa a quien te cuida Openmind. `npx openmind-host doctor` dice qué falta.",
        ),
    }
}
