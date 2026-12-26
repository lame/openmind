//! The sentences Openmind itself sends to people. A text that is missing in a language does not
//! compile.

use openmind_core::locale::Locale;
use openmind_ports::effects::Notice;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Language {
    English,
    Spanish,
}

/// English for a language we have no words in.
fn language(locale: &Locale) -> Language {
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
            };
            Letter {
                subject: format!("{what} at {company}"),
                text: format!(
                    "{what} at {company}.\n\nIf that was you, there is nothing to do. If it was \
                     not, sign in with a code by email, set a new password and tell the studio.\n"
                ),
            }
        }
        Language::Spanish => {
            let what = match notice {
                Notice::PasswordChanged => "Se cambió tu contraseña",
                Notice::SecondFactorAdded => "Se añadió una aplicación de autenticación",
                Notice::SecondFactorRemoved => "Se quitó tu aplicación de autenticación",
                Notice::PasskeyAdded => "Se añadió una llave de acceso",
                Notice::PasskeyRemoved => "Se quitó una llave de acceso",
            };
            Letter {
                subject: format!("{what} en {company}"),
                text: format!(
                    "{what} en {company}.\n\nSi fuiste tú, no tienes que hacer nada. Si no, entra \
                     con un código por correo, pon una contraseña nueva y avisa al estudio.\n"
                ),
            }
        }
    }
}
