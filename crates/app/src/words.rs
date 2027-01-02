//! The sentences Openmind itself sends to people. A text that is missing in a language does not
//! compile.

use std::collections::BTreeSet;

use openmind_contract::marketing::PostBody;
use openmind_contract::places::Address;
use openmind_core::flag::Environment;
use openmind_core::locale::Locale;
use openmind_core::role::{HeldRole, Role, RoleAt};
use openmind_core::social::Network;
use openmind_ports::effects::{CardNews, Notice};
use openmind_ports::repos::marketing::ChannelRow;

use crate::flags::telling::FlagNews;
use crate::marketing::sending::EndOfLetter;

pub(crate) mod books;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Language {
    English,
    Spanish,
}

/// English for a language we have no words in.
pub(crate) fn language(locale: &Locale) -> Language {
    match locale.as_str().split('-').next() {
        Some("es") => Language::Spanish,
        Some(_) | None => Language::English,
    }
}

/// What stands in the place of the name of a client who was erased.
pub fn erased_client(locale: &Locale) -> &'static str {
    match language(locale) {
        Language::English => "Erased client",
        Language::Spanish => "Cliente borrado",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letter {
    pub subject: String,
    pub text: String,
}

/// The code stands in the subject too, so a phone shows it without opening the email. It says at
/// which address the code belongs, because any other page that asks for it is a trap.
pub fn sign_in_code(
    locale: &Locale,
    (company, typed_at): (&str, Option<&str>),
    code: &str,
) -> Letter {
    let place = typed_at.map(|origin| origin.trim_start_matches("https://"));
    let only = match (language(locale), place) {
        (_, None) => String::new(),
        (Language::English, Some(place)) => format!(" Type it only at {place}."),
        (Language::Spanish, Some(place)) => format!(" Escríbelo solo en {place}."),
    };
    let (first, last) = code.split_at_checked(4).unwrap_or((code, ""));
    match language(locale) {
        Language::English => Letter {
            subject: format!("{first} {last} is your code for {company}"),
            text: format!(
                "Your code for {company} is {first} {last}. It works for 10 minutes.{only}\n\n\
                 If you did not ask for it, you can ignore this email. Never give the code to \
                 anyone, not even to us.\n"
            ),
        },
        Language::Spanish => Letter {
            subject: format!("{first} {last} es tu código para {company}"),
            text: format!(
                "Tu código para {company} es {first} {last}. Funciona durante 10 minutos.{only}\n\n\
                 Si no lo pediste, puedes ignorar este correo. Nunca le des el código a nadie, \
                 ni siquiera a nosotros.\n"
            ),
        },
    }
}

/// The test email of a rehearsal: a short code that proves emails can arrive at a studio's people.
pub fn move_test_email(locale: &Locale, code: &str) -> Letter {
    match language(locale) {
        Language::English => Letter {
            subject: format!("{code} is your code to move your studio"),
            text: format!(
                "This is the test email of your studio's move. Type this code to confirm that \
                 emails arrive: {code}\n\nIf you did not ask for it, you can ignore this email.\n"
            ),
        },
        Language::Spanish => Letter {
            subject: format!("{code} es tu código para mudar tu estudio"),
            text: format!(
                "Este es el correo de prueba de la mudanza de tu estudio. Escribe este código \
                 para confirmar que los correos llegan: {code}\n\nSi no lo pediste, puedes \
                 ignorar este correo.\n"
            ),
        },
    }
}

/// The code for a new address of someone who has an account. It says so, because whoever gets it
/// unasked would let a stranger use their address.
pub fn address_code(locale: &Locale, company: &str, code: &str) -> Letter {
    let (first, last) = code.split_at_checked(4).unwrap_or((code, ""));
    match language(locale) {
        Language::English => Letter {
            subject: format!("{first} {last} adds this address at {company}"),
            text: format!(
                "Someone wants to sign in at {company} with this email address. If that is you, \
                 type this code: {first} {last}. It works for 10 minutes.\n\n\
                 If it was not you, ignore this email, and give the code to nobody.\n"
            ),
        },
        Language::Spanish => Letter {
            subject: format!("{first} {last} añade esta dirección en {company}"),
            text: format!(
                "Alguien quiere entrar en {company} con esta dirección de correo. Si eres tú, \
                 escribe este código: {first} {last}. Funciona durante 10 minutos.\n\n\
                 Si no fuiste tú, ignora este correo y no le des el código a nadie.\n"
            ),
        },
    }
}

/// The person cannot undo it themselves, so they have to ask the studio.
fn is_by_staff(change: Change) -> bool {
    match change {
        Change::EmailAdded
        | Change::EmailRemoved
        | Change::MainEmailChanged
        | Change::RecordsJoined
        | Change::LetIn
        | Change::WorksHere
        | Change::GuardianSet
        | Change::GuardianAdded
        | Change::LooksAfter
        | Change::LooksAfterNoMore
        | Change::FactorsReset => true,
        Change::Password
        | Change::FactorAdded
        | Change::FactorRemoved
        | Change::PasskeyAdded
        | Change::PasskeyRemoved
        | Change::OwnEmailAdded
        | Change::OwnEmailRemoved
        | Change::OwnMainEmailChanged
        | Change::ServiceAdded
        | Change::ServiceRemoved
        | Change::RecoveryCodesRenewed
        | Change::RecoveryCodeUsed
        | Change::DeskPinSet
        | Change::ProgramAllowed => false,
    }
}

/// Tells a person that how they sign in was changed, in case it was someone else.
pub fn notice(locale: &Locale, company: &str, notice: Notice) -> Letter {
    match notice {
        Notice::Card(news) => card_news(locale, company, news),
        Notice::PasswordChanged => ways_changed(locale, company, Change::Password),
        Notice::SecondFactorAdded => ways_changed(locale, company, Change::FactorAdded),
        Notice::SecondFactorRemoved => ways_changed(locale, company, Change::FactorRemoved),
        Notice::PasskeyAdded => ways_changed(locale, company, Change::PasskeyAdded),
        Notice::PasskeyRemoved => ways_changed(locale, company, Change::PasskeyRemoved),
        Notice::EmailAdded => ways_changed(locale, company, Change::EmailAdded),
        Notice::EmailRemoved => ways_changed(locale, company, Change::EmailRemoved),
        Notice::MainEmailChanged => ways_changed(locale, company, Change::MainEmailChanged),
        Notice::RecordsJoined => ways_changed(locale, company, Change::RecordsJoined),
        Notice::LetIn => ways_changed(locale, company, Change::LetIn),
        Notice::WorksHere => ways_changed(locale, company, Change::WorksHere),
        Notice::GuardianSet => ways_changed(locale, company, Change::GuardianSet),
        Notice::GuardianAdded => ways_changed(locale, company, Change::GuardianAdded),
        Notice::LooksAfter => ways_changed(locale, company, Change::LooksAfter),
        Notice::LooksAfterNoMore => ways_changed(locale, company, Change::LooksAfterNoMore),
        Notice::MoveTicketMade => move_ticket_made(locale, company),
        Notice::MoveTicketTaken { address } => move_ticket_taken(locale, company, &address),
        Notice::SecondFactorReset => ways_changed(locale, company, Change::FactorsReset),
        Notice::OwnEmailAdded => ways_changed(locale, company, Change::OwnEmailAdded),
        Notice::OwnEmailRemoved => ways_changed(locale, company, Change::OwnEmailRemoved),
        Notice::OwnMainEmailChanged => ways_changed(locale, company, Change::OwnMainEmailChanged),
        Notice::ServiceAdded => ways_changed(locale, company, Change::ServiceAdded),
        Notice::ServiceRemoved => ways_changed(locale, company, Change::ServiceRemoved),
        Notice::RecoveryCodesRenewed => ways_changed(locale, company, Change::RecoveryCodesRenewed),
        Notice::RecoveryCodeUsed => ways_changed(locale, company, Change::RecoveryCodeUsed),
        Notice::DeskPinSet => ways_changed(locale, company, Change::DeskPinSet),
        Notice::ProgramAllowed => ways_changed(locale, company, Change::ProgramAllowed),
    }
}

fn role_name(role: &HeldRole, language: Language) -> &str {
    let named = match role {
        HeldRole::Named(role) => role,
        HeldRole::Custom { name, .. } => return name,
    };
    let (english, spanish) = match named {
        Role::Owner => ("Owner", "Dueña o dueño"),
        Role::Admin => ("Administrator", "Administración"),
        Role::Manager => ("Manager", "Gerencia"),
        Role::FrontDesk => ("Front desk", "Recepción"),
        Role::Instructor => ("Instructor", "Enseñanza"),
        Role::Bookkeeper => ("Bookkeeper", "Contabilidad"),
        Role::Marketer => ("Marketer", "Marketing"),
    };
    match language {
        Language::English => english,
        Language::Spanish => spanish,
    }
}

/// To someone who got a role: which one, and where to sign in.
pub(crate) fn works_here(
    locale: &Locale,
    company: &str,
    roles: &[RoleAt],
    address: Option<&str>,
) -> Letter {
    let language = language(locale);
    let names: BTreeSet<_> = roles
        .iter()
        .map(|one| role_name(&one.role, language))
        .collect();
    let names = names.into_iter().collect::<Vec<_>>().join(", ");
    let Letter { subject, text } = ways_changed(locale, company, Change::WorksHere);
    let (your_role, sign_in) = match language {
        Language::English => ("Your role", "Sign in with this email address"),
        Language::Spanish => ("Tu rol", "Entra con esta dirección de correo"),
    };
    let role = Some(names).filter(|names| !names.is_empty());
    let role = role.map(|names| format!("{your_role}: {names}\n"));
    let sign_in = address.map(|address| format!("{sign_in}: {address}/sign-in\n"));
    let parts: Vec<_> = [Some(text), role, sign_in].into_iter().flatten().collect();
    let text = parts.join("\n");
    Letter { subject, text }
}

fn move_ticket_made(locale: &Locale, company: &str) -> Letter {
    match language(locale) {
        Language::English => Letter {
            subject: format!("{company}: a ticket to move the studio was made"),
            text: format!(
                "Someone made a ticket to move {company} to another host. Whoever has it can \
                 take the studio's data to an instance of their own, so keep it safe. If you did \
                 not make it, sign in and stop the move. It ends in seven days if nobody takes it.\n"
            ),
        },
        Language::Spanish => Letter {
            subject: format!("{company}: se creó un código para mudar el estudio"),
            text: format!(
                "Alguien creó un código para mudar {company} a otro servidor. Quien lo tenga puede \
                 llevarse los datos del estudio a una instancia propia, así que guárdalo bien. Si \
                 no lo creaste tú, entra y detén la mudanza. Termina en siete días si nadie lo usa.\n"
            ),
        },
    }
}

fn move_ticket_taken(locale: &Locale, company: &str, address: &str) -> Letter {
    match language(locale) {
        Language::English => Letter {
            subject: format!("{company}: the ticket to move the studio was taken"),
            text: format!(
                "The ticket to move {company} was taken by {address}. If that was you, there is \
                 nothing to do. If it was not, sign in and stop the move. Stopping it keeps them \
                 from the data here, but they already have the root key, and it cannot be changed \
                 yet: they could open any backup that they get hold of.\n"
            ),
        },
        Language::Spanish => Letter {
            subject: format!("{company}: alguien usó el código para mudar el estudio"),
            text: format!(
                "El código para mudar {company} lo usó {address}. Si fuiste tú, no tienes que \
                 hacer nada. Si no, entra y detén la mudanza. Detenerla les cierra los datos de \
                 aquí, pero ya tienen la clave raíz, y todavía no se puede cambiar: podrían abrir \
                 cualquier copia de seguridad que consigan.\n"
            ),
        },
    }
}

/// About the card that a membership is charged to.
fn card_news(locale: &Locale, company: &str, news: CardNews) -> Letter {
    let (subject, text) = match language(locale) {
        Language::English => card_news_in_english(news),
        Language::Spanish => card_news_in_spanish(news),
    };
    Letter {
        subject: format!("{company}: {subject}"),
        text: format!("{text}\n\n{company}\n"),
    }
}

/// To a member of a studio that moved here. Their card did not come along.
pub(crate) fn card_wanted(locale: &Locale, company: &str, page: &str) -> Letter {
    match language(locale) {
        Language::English => Letter {
            subject: format!("{company}: Please save a card for your membership"),
            text: format!(
                "We have a new system for bookings and payments. Your membership came along as it \
                 was, but your card could not. Please save one here before your next payment:\n\n\
                 {page}\n\n\
                 Sign in with this email address. Your card goes straight to Stripe, and we never \
                 see its number.\n\n{company}\n"
            ),
        },
        Language::Spanish => Letter {
            subject: format!("{company}: Guarda una tarjeta para tu membresía, por favor"),
            text: format!(
                "Tenemos un nuevo sistema de reservas y pagos. Tu membresía sigue tal como estaba, \
                 pero tu tarjeta no pudo venir con ella. Guarda una aquí antes de tu próximo pago, \
                 por favor:\n\n\
                 {page}\n\n\
                 Entra con esta dirección de correo. Tu tarjeta va directo a Stripe, y nosotros \
                 nunca vemos su número.\n\n{company}\n"
            ),
        },
    }
}

fn card_news_in_english(news: CardNews) -> (&'static str, &'static str) {
    match news {
        CardNews::Declined => (
            "Your card was declined",
            "We could not charge your card for your membership. We will try it again in the next \
                 days, so there may be nothing to do. You can also sign in and pay with another card.",
        ),
        CardNews::DeclinedTooOften => (
            "Your card was declined",
            "We could not charge your card for your membership, and we will not try it again. \
                 Please sign in and pay with another card.",
        ),
        CardNews::DeclinedForGood => (
            "Your card no longer works",
            "We could not charge your card for your membership, and your bank says that it will \
                 not work again. Please sign in and pay with another card.",
        ),
        CardNews::BankAsks => (
            "Your bank wants you to confirm a payment",
            "We could not charge your card for your membership, because your bank wants to hear \
                 from you first. Please sign in and pay there.",
        ),
        CardNews::NoCard => (
            "Your membership is due",
            "A new period of your membership has begun, and we have no card to charge it to. \
                 Please sign in and pay within a week, or pay at the studio.",
        ),
        CardNews::EndedUnpaid => (
            "Your membership has ended with an open bill",
            "Your membership has ended, and its last bill is not paid yet. Please sign in and \
                 pay it, or ask the studio.",
        ),
        CardNews::StandsStill => (
            "Your membership is on hold",
            "Your membership is not paid, so you cannot book with it for now. Sign in and pay, \
                 or ask the studio. Then it goes on at once.",
        ),
    }
}

fn card_news_in_spanish(news: CardNews) -> (&'static str, &'static str) {
    match news {
        CardNews::Declined => (
            "Tu tarjeta fue rechazada",
            "No pudimos cobrar tu membresía a tu tarjeta. Lo intentaremos de nuevo en los \
                 próximos días, así que quizá no tengas que hacer nada. También puedes entrar y \
                 pagar con otra tarjeta.",
        ),
        CardNews::DeclinedTooOften => (
            "Tu tarjeta fue rechazada",
            "No pudimos cobrar tu membresía a tu tarjeta, y no lo intentaremos de nuevo. Entra y \
                 paga con otra tarjeta, por favor.",
        ),
        CardNews::DeclinedForGood => (
            "Tu tarjeta ya no funciona",
            "No pudimos cobrar tu membresía a tu tarjeta, y tu banco dice que no volverá a \
                 funcionar. Entra y paga con otra tarjeta, por favor.",
        ),
        CardNews::BankAsks => (
            "Tu banco quiere que confirmes un pago",
            "No pudimos cobrar tu membresía a tu tarjeta, porque tu banco quiere que lo confirmes \
                 antes. Entra y paga allí, por favor.",
        ),
        CardNews::NoCard => (
            "Tu membresía está por pagar",
            "Empezó un nuevo período de tu membresía y no tenemos una tarjeta para cobrarlo. \
                 Entra y paga en el plazo de una semana, o paga en el estudio.",
        ),
        CardNews::EndedUnpaid => (
            "Tu membresía terminó con una cuenta por pagar",
            "Tu membresía terminó y su última cuenta aún no está pagada. Entra y págala, o \
                 pregunta en el estudio.",
        ),
        CardNews::StandsStill => (
            "Tu membresía está en pausa",
            "Tu membresía no está pagada, así que por ahora no puedes reservar con ella. Entra y \
                 paga, o pregunta en el estudio. Después sigue de inmediato.",
        ),
    }
}

/// How someone signs in changed in this way.
#[derive(Clone, Copy)]
enum Change {
    Password,
    FactorAdded,
    FactorRemoved,
    PasskeyAdded,
    PasskeyRemoved,
    EmailAdded,
    EmailRemoved,
    MainEmailChanged,
    RecordsJoined,
    LetIn,
    WorksHere,
    GuardianSet,
    GuardianAdded,
    LooksAfter,
    LooksAfterNoMore,
    FactorsReset,
    OwnEmailAdded,
    OwnEmailRemoved,
    OwnMainEmailChanged,
    ServiceAdded,
    ServiceRemoved,
    RecoveryCodesRenewed,
    RecoveryCodeUsed,
    DeskPinSet,
    ProgramAllowed,
}

fn what_changed(change: Change) -> &'static str {
    match change {
        Change::Password => "Your password was changed",
        Change::FactorAdded => "An authenticator app was added",
        Change::FactorRemoved => "Your authenticator app was removed",
        Change::PasskeyAdded => "A passkey was added",
        Change::PasskeyRemoved => "A passkey was removed",
        Change::EmailAdded => "The studio added another email address for you",
        Change::EmailRemoved => "The studio removed this email address from your account",
        Change::MainEmailChanged => "The studio now writes to another email address of yours",
        Change::RecordsJoined => "The studio joined two records of you into one",
        Change::LetIn => {
            "The studio let another email address sign in to your account, and removed your saved cards"
        }
        Change::WorksHere => {
            "The studio gave you a role, and only the email address it chose now signs you in"
        }
        Change::GuardianSet => "Someone else can now book or pay for you",
        Change::GuardianAdded => "Someone else can now book or pay for someone you look after",
        Change::LooksAfter => "You can now book or pay for someone else",
        Change::LooksAfterNoMore => "You no longer book or pay for someone else",
        Change::FactorsReset => "The studio took away your passkeys and authenticator app",
        Change::OwnEmailAdded => "Another email address was added to your account",
        Change::OwnEmailRemoved => "This email address was removed from your account",
        Change::OwnMainEmailChanged => "Messages for you now go to another email address",
        Change::ServiceAdded => "Another service, such as Google, now signs you in",
        Change::ServiceRemoved => "Another service no longer signs you in",
        Change::RecoveryCodesRenewed => {
            "You have new recovery codes, and the old ones no longer work"
        }
        Change::RecoveryCodeUsed => "One of your recovery codes was used",
        Change::DeskPinSet => "You have a new PIN for the front desk",
        Change::ProgramAllowed => "A program can now act for you",
    }
}

fn what_changed_in_spanish(change: Change) -> &'static str {
    match change {
        Change::Password => "Se cambió tu contraseña",
        Change::FactorAdded => "Se añadió una aplicación de autenticación",
        Change::FactorRemoved => "Se quitó tu aplicación de autenticación",
        Change::PasskeyAdded => "Se añadió una llave de acceso",
        Change::PasskeyRemoved => "Se quitó una llave de acceso",
        Change::EmailAdded => "El estudio añadió otra dirección de correo para ti",
        Change::EmailRemoved => "El estudio quitó esta dirección de correo de tu cuenta",
        Change::MainEmailChanged => "El estudio ahora te escribe a otra dirección de correo",
        Change::RecordsJoined => "El estudio unió dos fichas tuyas en una",
        Change::LetIn => {
            "El estudio dejó entrar a tu cuenta con otra dirección de correo y quitó tus tarjetas guardadas"
        }
        Change::WorksHere => {
            "El estudio te dio un rol, y ahora solo entras con la dirección de correo que eligió"
        }
        Change::GuardianSet => "Otra persona ya puede reservar o pagar por ti",
        Change::GuardianAdded => {
            "Otra persona ya puede reservar o pagar por alguien a quien cuidas"
        }
        Change::LooksAfter => "Ya puedes reservar o pagar por otra persona",
        Change::LooksAfterNoMore => "Ya no reservas ni pagas por otra persona",
        Change::FactorsReset => {
            "El estudio quitó tus llaves de acceso y tu aplicación de autenticación"
        }
        Change::OwnEmailAdded => "Se añadió otra dirección de correo a tu cuenta",
        Change::OwnEmailRemoved => "Se quitó esta dirección de correo de tu cuenta",
        Change::OwnMainEmailChanged => "Tus mensajes ahora llegan a otra dirección de correo",
        Change::ServiceAdded => "Ya puedes entrar con otro servicio, como Google",
        Change::ServiceRemoved => "Ya no puedes entrar con otro servicio",
        Change::RecoveryCodesRenewed => {
            "Tienes códigos de recuperación nuevos, y los anteriores ya no sirven"
        }
        Change::RecoveryCodeUsed => "Se usó uno de tus códigos de recuperación",
        Change::DeskPinSet => "Tienes un PIN nuevo para la recepción",
        Change::ProgramAllowed => "Un programa ya puede actuar por ti",
    }
}

fn ways_changed(locale: &Locale, company: &str, change: Change) -> Letter {
    match language(locale) {
        Language::English => {
            let what = what_changed(change);
            Letter {
                subject: format!("{what} at {company}"),
                text: if is_by_staff(change) {
                    format!(
                        "{what} at {company}.\n\nIf you asked for it, there is nothing to do. If \
                         you did not, tell the studio, and ask them to put it right.\n"
                    )
                } else {
                    format!(
                        "{what} at {company}.\n\nIf that was you, there is nothing to do. If it was \
                     not, sign in with a code by email, set a new password and tell the studio.\n"
                    )
                },
            }
        }
        Language::Spanish => {
            let what = what_changed_in_spanish(change);
            Letter {
                subject: format!("{what} en {company}"),
                text: if is_by_staff(change) {
                    format!(
                        "{what} en {company}.\n\nSi lo pediste tú, no tienes que hacer nada. Si \
                         no, avisa al estudio y pide que lo corrijan.\n"
                    )
                } else {
                    format!(
                        "{what} en {company}.\n\nSi fuiste tú, no tienes que hacer nada. Si no, entra \
                     con un código por correo, pon una contraseña nueva y avisa al estudio.\n"
                    )
                },
            }
        }
    }
}

/// Names are the same in every language.
fn network(network: Network) -> &'static str {
    match network {
        Network::Instagram => "Instagram",
        Network::Facebook => "Facebook",
        Network::GoogleBusiness => "Google",
        Network::Tiktok => "TikTok",
        Network::Youtube => "YouTube",
        Network::Threads => "Threads",
        Network::Pinterest => "Pinterest",
        Network::Linkedin => "LinkedIn",
    }
}

/// The words of the post stand alone between two lines, so they are easy to copy.
pub fn time_to_post(locale: &Locale, channel: &ChannelRow, body: &PostBody) -> Letter {
    let (network, name) = (network(channel.network), &channel.name);
    let link = channel.link.as_deref().map(|link| format!("\n{link}\n"));
    let link = link.unwrap_or_default();
    let (subject, start, first_comment, pictures, end) = match language(locale) {
        Language::English => (
            format!("Time to post on {network}: {name}"),
            "This post is approved and its time has come. Copy the words and post them.",
            "The first comment:",
            "It has pictures. You find them with the post in the marketing calendar.",
            "When it is out, mark it as posted in the marketing calendar.",
        ),
        Language::Spanish => (
            format!("Es hora de publicar en {network}: {name}"),
            "Esta publicación está aprobada y llegó su hora. Copia el texto y publícalo.",
            "El primer comentario:",
            "Lleva imágenes. Las encuentras con la publicación en el calendario de marketing.",
            "Cuando esté publicada, márcala como publicada en el calendario de marketing.",
        ),
    };
    let mut words = [body.title.as_typed(), body.text.as_typed()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    if !body.first_comment.as_typed().is_empty() {
        words = format!("{words}\n\n{first_comment}\n\n{}", body.first_comment);
    }
    if !body.media.is_empty() {
        words = format!("{words}\n\n----\n\n{pictures}");
    }
    Letter {
        subject,
        text: format!("{start}\n{link}\n----\n\n{words}\n\n----\n\n{end}\n"),
    }
}

/// What a test did to a flag by itself, and what the reader can do now.
pub fn news_of_flag(
    locale: &Locale,
    (flag, test): (&str, &str),
    environment: Environment,
    news: &FlagNews,
) -> Letter {
    let language = language(locale);
    let (what, why, next) = match language {
        Language::English => flag_news(news),
        Language::Spanish => flag_news_in_spanish(news),
    };
    let (place, labels, end) = match (language, environment) {
        (Language::English, Environment::Live) => (
            "on the live site",
            ["Flag", "Test"],
            "You find both in the marketing hub, under Flags.",
        ),
        (Language::English, Environment::Test) => (
            "in the test environment",
            ["Flag", "Test"],
            "You find both in the marketing hub, under Flags.",
        ),
        (Language::Spanish, Environment::Live) => (
            "en el sitio publicado",
            ["Interruptor", "Prueba"],
            "Encuentras los dos en el centro de marketing, en Interruptores.",
        ),
        (Language::Spanish, Environment::Test) => (
            "en el entorno de pruebas",
            ["Interruptor", "Prueba"],
            "Encuentras los dos en el centro de marketing, en Interruptores.",
        ),
    };
    let [of_flag, of_test] = labels;
    Letter {
        subject: format!("{flag}: {what}"),
        text: format!(
            "{why}\n\n{of_flag}: {flag}, {place}\n{of_test}: {test}\n\n{next}\n\n{end}\n"
        ),
    }
}

/// What happened, why, and what to do now.
fn flag_news(news: &FlagNews) -> (&'static str, String, &'static str) {
    match news {
        FlagNews::WentBack { metric } => (
            "the change was taken back",
            format!("“{metric}” got worse with the new variation, so everyone has the old one again."),
            "Look at the results before you try again.",
        ),
        FlagNews::HeldForWorse { metric } => (
            "the change stands still",
            format!("“{metric}” got worse with the new variation, so it stands still where it was."),
            "The page of the flag says who has it. Look at the results, and then let the change go on or go back.",
        ),
        FlagNews::HeldForShares => (
            "the change stands still",
            "The numbers of visitors do not fit the shares, so something counts wrong and nobody can say whether the change does harm.".to_owned(),
            "Check whether the page works with the new variation, and then let the change go on or go back.",
        ),
        FlagNews::HeldForVisitors => (
            "the change stands still",
            "Too few visitors came to say whether the change does harm, so it waits before everyone gets it. The test goes on.".to_owned(),
            "Let the change go on when enough visitors came, or go back.",
        ),
        FlagNews::TooFew => (
            "everyone has the new variation",
            "The change reached everyone before enough visitors came to say whether it does harm.".to_owned(),
            "Look at the numbers yourself, and go back if something is wrong.",
        ),
    }
}

fn flag_news_in_spanish(news: &FlagNews) -> (&'static str, String, &'static str) {
    match news {
        FlagNews::WentBack { metric } => (
            "el cambio se deshizo",
            format!("“{metric}” empeoró con la variación nueva, así que todos tienen otra vez la anterior."),
            "Mira los resultados antes de intentarlo de nuevo.",
        ),
        FlagNews::HeldForWorse { metric } => (
            "el cambio está detenido",
            format!("“{metric}” empeoró con la variación nueva, así que el cambio se detuvo donde estaba."),
            "La página del interruptor dice quién la tiene. Mira los resultados y decide si el cambio sigue o vuelve atrás.",
        ),
        FlagNews::HeldForShares => (
            "el cambio está detenido",
            "La cantidad de visitantes no corresponde a las partes: algo se cuenta mal y nadie puede decir si el cambio hace daño.".to_owned(),
            "Revisa si la página funciona con la variación nueva y decide si el cambio sigue o vuelve atrás.",
        ),
        FlagNews::HeldForVisitors => (
            "el cambio está detenido",
            "Vinieron muy pocos visitantes para decir si el cambio hace daño, así que espera antes de llegar a todos. La prueba continúa.".to_owned(),
            "Deja que el cambio siga cuando haya suficientes visitantes, o vuelve atrás.",
        ),
        FlagNews::TooFew => (
            "todos tienen la variación nueva",
            "El cambio llegó a todos antes de que vinieran suficientes visitantes para decir si hace daño.".to_owned(),
            "Mira los números y vuelve atrás si algo anda mal.",
        ),
    }
}

/// An address on lines of its own, as on an envelope.
fn envelope(address: &Address) -> String {
    let place = [
        address.city.as_typed(),
        address.region.as_typed(),
        address.postal_code.as_typed(),
    ];
    let place: Vec<_> = place.into_iter().filter(|part| !part.is_empty()).collect();
    let place = place.join(" ");
    let mut lines = address.street();
    lines.extend([place.as_str(), address.country.as_typed()]);
    lines.join("\n")
}

/// Why someone gets an email with news, an offer or a reminder, and how they stop them.
#[derive(Clone, Copy, Debug)]
pub struct WhyAnEmail<'a> {
    /// They said yes to news and offers. Otherwise it is because they come here.
    pub agreed: bool,
    pub stop: &'a str,
    /// Where they pause only emails like this one.
    pub pause: Option<&'a str>,
}

/// How every such email ends: who sends it, from where, why, and how to stop them.
pub fn end_of_marketing(locale: &Locale, end: &EndOfLetter, why: &WhyAnEmail<'_>) -> String {
    let company = &end.company;
    let WhyAnEmail {
        agreed,
        stop,
        pause,
    } = why;
    let (reason, pause_text, stop_text) = match (language(locale), agreed) {
        (Language::English, true) => (
            format!("You get this email because you agreed to news and offers from {company}."),
            "No more emails like this one",
            "Stop these emails",
        ),
        (Language::English, false) => (
            format!("You get this email because you are a client of {company}."),
            "No more emails like this one",
            "Stop these emails and all news and offers",
        ),
        (Language::Spanish, true) => (
            format!(
                "Recibes este correo porque aceptaste recibir novedades y ofertas de {company}."
            ),
            "No recibir más correos como este",
            "Dejar de recibir estos correos",
        ),
        (Language::Spanish, false) => (
            format!("Recibes este correo porque eres cliente de {company}."),
            "No recibir más correos como este",
            "Dejar de recibir estos correos, y también novedades y ofertas",
        ),
    };
    let pause = pause.map_or_else(String::new, |link| format!("{pause_text}: {link}\n"));
    let envelope = envelope(&end.address);
    let studio = &end.studio;
    format!("--\n{studio}\n{envelope}\n\n{reason}\n{pause}{stop_text}: {stop}\n")
}

/// Above an email: where its reader chooses another language, said in that one.
pub fn in_another_language(others: &[Locale], page: &str) -> String {
    let line = |other: &Locale| match other.as_str().split('-').next() {
        Some("en") => format!("In English: {page}\n"),
        Some("es") => format!("En español: {page}\n"),
        _ => String::new(),
    };
    let lines: String = others.iter().map(line).collect();
    if lines.is_empty() {
        lines
    } else {
        format!("{lines}\n")
    }
}

/// Before the link to the answers of an email.
pub fn answer_here(locale: &Locale) -> &'static str {
    match language(locale) {
        Language::English => "Tell us with one tap, if you like",
        Language::Spanish => "Cuéntanoslo con un toque, si quieres",
    }
}

/// Before the link to more time on a pass.
pub fn more_days_here(locale: &Locale, days: u16) -> String {
    match (language(locale), days) {
        (Language::English, 1) => "Need more time? Add 1 day to your pass".to_owned(),
        (Language::English, days) => format!("Need more time? Add {days} days to your pass"),
        (Language::Spanish, 1) => "¿Necesitas más tiempo? Agrega 1 día a tu pase".to_owned(),
        (Language::Spanish, days) => {
            format!("¿Necesitas más tiempo? Agrega {days} días a tu pase")
        }
    }
}

/// Above a test that someone sent themselves.
pub fn test_note(locale: &Locale, is_automatic: bool) -> &'static str {
    match (language(locale), is_automatic) {
        (Language::English, false) => {
            "This is a test that you sent yourself. Nobody else got it. The link to stop these emails is your own and works."
        }
        (Language::English, true) => {
            "This is a test that you sent yourself. Nobody else got it. The link to stop these emails is your own and works. The page for answers, offers and languages opens only from a real one."
        }
        (Language::Spanish, false) => {
            "Esta es una prueba que pediste para ti. Nadie más la recibió. El enlace para dejar de recibir estos correos es el tuyo y funciona."
        }
        (Language::Spanish, true) => {
            "Esta es una prueba que pediste para ti. Nadie más la recibió. El enlace para dejar de recibir estos correos es el tuyo y funciona. La página para respuestas, ofertas e idiomas solo se abre desde un correo de verdad."
        }
    }
}

/// The subject of a test, so whoever gets it knows that it is not the real one.
pub fn test_subject(locale: &Locale, subject: &str) -> String {
    match language(locale) {
        Language::English => format!("Test: {subject}"),
        Language::Spanish => format!("Prueba: {subject}"),
    }
}

/// What is left on a pass.
pub fn visits_left(locale: &Locale, left: Option<u32>) -> String {
    match (language(locale), left) {
        (Language::English, None) => "visits without a limit".to_owned(),
        (Language::English, Some(1)) => "1 visit".to_owned(),
        (Language::English, Some(left)) => format!("{left} visits"),
        (Language::Spanish, None) => "visitas sin límite".to_owned(),
        (Language::Spanish, Some(1)) => "1 visita".to_owned(),
        (Language::Spanish, Some(left)) => format!("{left} visitas"),
    }
}
