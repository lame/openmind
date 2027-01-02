//! Emails to the owners when their installation needs a person, for one that nobody else watches.
//! The emails may be what is broken, so this never replaces a look from outside.

use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{Id, Person};
use openmind_core::sign_in::after;
use openmind_core::variable::Variable;
use openmind_core::watch::{Outgoing, Told, Trouble, Vigil, troubles};
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::messages::OutgoingMessage;
use openmind_ports::repos::Repos;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::watch::Unsent;

use super::{look, unsent};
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

const HEALTH: &str = "/settings/health";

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
    if ask.secrets.variables.get(Variable::EmailFrom).is_some() {
        // After the look, so that what still can't go out is not taken for mended.
        repos.effects().try_mail_again(ask.now)?;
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

fn is_about_sending(trouble: Trouble) -> bool {
    matches!(trouble, Trouble::SendingStuck | Trouble::SendingFailed)
}

/// An email about emails that could not go out goes out with them, once the sender is ready.
fn is_mended(told: &Told, repos: &dyn Repos, now: Timestamp) -> Result<bool, DbFault> {
    if told.is_over || !told.troubles.iter().copied().all(is_about_sending) {
        return Ok(false);
    }
    let here = look(repos, now)?.map(|looked| troubles(&looked.seen));
    Ok(!here.into_iter().flatten().any(is_about_sending))
}

/// `None` if what it is about is over by now, if something else was told since, or if a restore put another time in its place.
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
    if is_mended(&told, repos, now)? {
        return Ok(None);
    }
    let zone = repos.company().time_zone()?;
    let since = moment(told.since, &zone, &to.locale);
    let header = to.header(now);
    let (subject, parts) = if told.is_over {
        over(&told, &since, &header)
    } else {
        let when = |at| moment(at, &zone, &to.locale);
        trouble(
            &told,
            &since,
            &unsent_lines(&unsent(repos, now)?, when, &header),
            &header,
        )
    };
    let subject = format!("{}: {subject}", to.company);
    let letter = header.letter(subject, &parts);
    Ok(Some(to.message(letter, None)))
}

/// How one of a kind and several are called.
struct Kind {
    one: (&'static str, &'static str),
    many: (&'static str, &'static str),
}

fn kind(what: Outgoing) -> Kind {
    match what {
        Outgoing::Cards => Kind {
            one: (
                "payment, refund or saved card",
                "pago, reembolso o tarjeta guardada",
            ),
            many: (
                "payments, refunds or saved cards",
                "pagos, reembolsos o tarjetas guardadas",
            ),
        },
        Outgoing::Mail => Kind {
            one: ("email", "correo"),
            many: ("emails", "correos"),
        },
        Outgoing::Texts => Kind {
            one: ("text message", "mensaje de texto"),
            many: ("text messages", "mensajes de texto"),
        },
        Outgoing::Marketing => Kind {
            one: (
                "email with news or offers",
                "correo con novedades u ofertas",
            ),
            many: (
                "emails with news or offers",
                "correos con novedades u ofertas",
            ),
        },
        Outgoing::Apps => Kind {
            one: (
                "change for a connected app",
                "cambio para una app conectada",
            ),
            many: ("changes for connected apps", "cambios para apps conectadas"),
        },
        Outgoing::Websites => Kind {
            one: ("piece of news for your website", "aviso para tu sitio web"),
            many: (
                "pieces of news for your website",
                "avisos para tu sitio web",
            ),
        },
        Outgoing::Others => Kind {
            one: (
                "other piece of work, such as for a file or a video",
                "trabajo de otro tipo, como para un archivo o un video",
            ),
            many: (
                "other pieces of work, such as for files or videos",
                "trabajos de otro tipo, como para archivos o videos",
            ),
        },
    }
}

/// The page to open, and where it is.
fn page(what: Outgoing) -> ((&'static str, &'static str), &'static str) {
    match what {
        Outgoing::Cards => (
            ("Settings, Payments", "Ajustes, Pagos"),
            "/settings/payments",
        ),
        Outgoing::Mail => (
            (
                "If their addresses are right, look at the one that emails come from, under Settings, Variables and secrets",
                "Si sus direcciones están bien, mira aquella de la que salen los correos, en Ajustes, Variables y secretos",
            ),
            "/settings/variables",
        ),
        Outgoing::Texts => (
            ("Settings, Text messages", "Ajustes, Mensajes de texto"),
            "/settings/texts",
        ),
        Outgoing::Marketing => (
            (
                "Settings, Variables and secrets",
                "Ajustes, Variables y secretos",
            ),
            "/settings/variables",
        ),
        Outgoing::Apps => (
            ("Settings, Connected apps", "Ajustes, Apps conectadas"),
            "/settings/connections",
        ),
        Outgoing::Websites => (
            ("Settings, Websites", "Ajustes, Sitios web"),
            "/settings/websites",
        ),
        Outgoing::Others => (
            ("Settings, System health", "Ajustes, Estado del sistema"),
            "/settings/health",
        ),
    }
}

/// "Not sent: 2 emails, the last on Friday, January 1 at 10:30 AM." For each kind, and where to look.
fn unsent_lines(
    unsent: &[Unsent],
    when: impl Fn(Timestamp) -> String,
    header: &Header<'_>,
) -> Vec<String> {
    let lines = unsent.iter().map(|one| {
        let kind = kind(one.what);
        let count = |number: u64| {
            let (english, spanish) = if number == 1 { kind.one } else { kind.many };
            format!("{number} {}", header.say(english, spanish))
        };
        let gone = one.given_up_at.map(|at| {
            let (what, at) = (count(one.given_up), when(at));
            header.say(
                &format!("Not sent: {what}, last tried on {at}."),
                &format!(
                    "Sin enviar: {what}, último intento el {}.",
                    at.trim_end_matches('.')
                ),
            )
        });
        let waits = (one.waits > 0).then(|| {
            let what = count(one.waits);
            header.say(
                &format!("Late, and still tried: {what}."),
                &format!("Con retraso, y se sigue intentando: {what}."),
            )
        });
        let (name, path) = page(one.what);
        let (english, spanish) = name;
        let page = header
            .link(name, path)
            .unwrap_or_else(|| header.say(&format!("{english}."), &format!("{spanish}.")));
        let lines = [gone, waits, Some(page)].into_iter().flatten();
        lines.collect::<Vec<_>>().join("\n")
    });
    lines.collect()
}

fn trouble(
    told: &Told,
    since: &str,
    unsent: &[String],
    header: &Header<'_>,
) -> (String, Vec<String>) {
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
    let is_about_sending = told.troubles.iter().copied().any(is_about_sending);
    let unsent = unsent.iter().filter(|_| is_about_sending).cloned();
    let page = header.link(("System health", "Estado del sistema"), HEALTH);
    let last = [Some(last), page].into_iter().flatten();
    let last = last.collect::<Vec<_>>().join("\n");
    let parts = std::iter::once(first)
        .chain(each)
        .chain(unsent)
        .chain([last]);
    let subject = header.say("Openmind needs you", "Openmind te necesita");
    (subject, parts.collect())
}

fn over(told: &Told, since: &str, header: &Header<'_>) -> (String, Vec<String>) {
    if told.troubles.contains(&Trouble::SendingFailed) {
        // They count for a day only, so nobody may have done anything about them.
        let part = header.say(
            &format!("Since we wrote to you on {since}, nothing more went wrong. But what had been given up may never have been sent, and what waited for you may still do so. The email that told you of it says what it was, and where to look."),
            &format!("Desde que te escribimos el {since}, no falló nada más. Pero puede que lo que se abandonó nunca se haya enviado, y lo que te esperaba quizá siga esperando. El correo que te avisó dice qué era y dónde mirar."),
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
            "Messages, payments or changes at another service do not get through.",
            "Hay mensajes, pagos o cambios en otro servicio que no llegan.",
        ),
        Trouble::SendingFailed => (
            "Messages, payments or changes at another service were given up, or wait for you.",
            "Se abandonaron mensajes, pagos o cambios en otro servicio, o te esperan.",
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
