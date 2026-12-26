//! The sentences Openmind itself sends to people. A text that is missing in a language does not
//! compile.

use openmind_contract::marketing::PostBody;
use openmind_core::locale::Locale;
use openmind_core::social::Network;
use openmind_ports::effects::Notice;
use openmind_ports::repos::marketing::ChannelRow;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letter {
    pub subject: String,
    pub text: String,
}

/// The code stands in the subject too, so a phone shows it without opening the email.
pub fn sign_in_code(locale: &Locale, company: &str, code: &str) -> Letter {
    let (first, last) = code.split_at_checked(4).unwrap_or((code, ""));
    match language(locale) {
        Language::English => Letter {
            subject: format!("{first} {last} is your code for {company}"),
            text: format!(
                "Your code for {company} is {first} {last}. It works for 10 minutes.\n\n\
                 If you did not ask for it, you can ignore this email. Never give the code to \
                 anyone, not even to us.\n"
            ),
        },
        Language::Spanish => Letter {
            subject: format!("{first} {last} es tu código para {company}"),
            text: format!(
                "Tu código para {company} es {first} {last}. Funciona durante 10 minutos.\n\n\
                 Si no lo pediste, puedes ignorar este correo. Nunca le des el código a nadie, \
                 ni siquiera a nosotros.\n"
            ),
        },
    }
}

/// The person cannot undo it themselves, so they have to ask the studio.
fn is_by_staff(notice: Notice) -> bool {
    match notice {
        Notice::EmailAdded | Notice::EmailRemoved | Notice::MainEmailChanged => true,
        Notice::PasswordChanged
        | Notice::SecondFactorAdded
        | Notice::SecondFactorRemoved
        | Notice::PasskeyAdded
        | Notice::PasskeyRemoved => false,
    }
}

/// Tells a person that how they sign in was changed, in case it was someone else.
pub fn notice(locale: &Locale, company: &str, notice: Notice) -> Letter {
    match language(locale) {
        Language::English => {
            let what = match notice {
                Notice::PasswordChanged => "Your password was changed",
                Notice::SecondFactorAdded => "An authenticator app was added",
                Notice::SecondFactorRemoved => "Your authenticator app was removed",
                Notice::PasskeyAdded => "A passkey was added",
                Notice::PasskeyRemoved => "A passkey was removed",
                Notice::EmailAdded => "The studio added another email address for you",
                Notice::EmailRemoved => "The studio removed this email address from your account",
                Notice::MainEmailChanged => {
                    "The studio now writes to another email address of yours"
                }
            };
            Letter {
                subject: format!("{what} at {company}"),
                text: if is_by_staff(notice) {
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
            let what = match notice {
                Notice::PasswordChanged => "Se cambió tu contraseña",
                Notice::SecondFactorAdded => "Se añadió una aplicación de autenticación",
                Notice::SecondFactorRemoved => "Se quitó tu aplicación de autenticación",
                Notice::PasskeyAdded => "Se añadió una llave de acceso",
                Notice::PasskeyRemoved => "Se quitó una llave de acceso",
                Notice::EmailAdded => "El estudio añadió otra dirección de correo para ti",
                Notice::EmailRemoved => "El estudio quitó esta dirección de correo de tu cuenta",
                Notice::MainEmailChanged => {
                    "El estudio ahora te escribe a otra dirección de correo"
                }
            };
            Letter {
                subject: format!("{what} en {company}"),
                text: if is_by_staff(notice) {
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
    let mut words = [body.title.as_str(), body.text.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    if !body.first_comment.is_empty() {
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
