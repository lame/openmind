//! What the emails that send themselves say until a studio writes its own words. They promise
//! nothing, guess nothing about anyone's life, and ask for no reason.

use openmind_contract::typed::Line;
use std::collections::BTreeMap;

use openmind_contract::auto_emails::AutoLetter;
use openmind_core::auto_email::Occasion;
use openmind_core::locale::Locale;

use crate::words::{Language, language};

type Words = (&'static str, &'static str, &'static str);

fn english(occasion: Occasion) -> Words {
    match occasion {
        Occasion::FirstVisit => (
            "Thank you for coming, {name}",
            "Hi {name},\n\nThank you for your first visit. We hope you felt welcome.\n\nIf there is something you hope for from your classes, or something we can do better, we would like to know.",
            "See the next classes",
        ),
        Occasion::StayedAway => (
            "We would love to see you again",
            "Hi {name},\n\nIt has been a while. There is no need to explain. If you feel like coming back, you are always welcome.",
            "See the next classes",
        ),
        Occasion::FreeClass => (
            "A class on us, {name}",
            "Hi {name},\n\nIt has been a while, and you are always welcome. If you would like to come again, your next visit is on us. You can take it in the next 30 days.\n\nIf now is not the time, that is fine too.",
            "Take your free class",
        ),
        Occasion::PassEndsSoon => (
            "Your pass is good until {last_day}",
            "Hi {name},\n\nYou have {left} on your pass. Its last day is {last_day}, so there is still time to use it.",
            "Book a class",
        ),
        Occasion::PassEndsLast => (
            "Your pass ends on {last_day}",
            "Hi {name},\n\nA short reminder: you still have {left} on your pass, and its last day is {last_day}.\n\nIf you can't come before then, talk to us.",
            "Book a class",
        ),
        Occasion::BringFriend => (
            "Bring a friend",
            "Hi {name},\n\nIt is good to see you so often. If you know someone who would like it here too, bring them along. In your account you find a link for them, and what it brings you both.",
            "Get your link",
        ),
        Occasion::Review => (
            "How do you like it here?",
            "Hi {name},\n\nYou have come often lately, and we are glad. Would you tell others what it is like here, in your own words? It helps people who look for a studio.",
            "Write a review",
        ),
    }
}

fn spanish(occasion: Occasion) -> Words {
    match occasion {
        Occasion::FirstVisit => (
            "Gracias por venir, {name}",
            "Hola, {name}:\n\nGracias por tu primera visita. Esperamos que te hayas sentido a gusto.\n\nSi esperas algo en especial de tus clases, o hay algo que podamos hacer mejor, nos gustaría saberlo.",
            "Ver las próximas clases",
        ),
        Occasion::StayedAway => (
            "Nos encantaría verte de nuevo",
            "Hola, {name}:\n\nHace tiempo que no nos vemos. No hace falta que nos expliques nada. Si tienes ganas de volver, aquí siempre hay lugar para ti.",
            "Ver las próximas clases",
        ),
        Occasion::FreeClass => (
            "Una clase de regalo, {name}",
            "Hola, {name}:\n\nHace tiempo que no nos vemos, y aquí siempre hay lugar para ti. Si te gustaría volver, tu próxima visita va por nuestra cuenta. Puedes aceptarla en los próximos 30 días.\n\nSi ahora no es el momento, también está bien.",
            "Aceptar tu clase gratis",
        ),
        Occasion::PassEndsSoon => (
            "Tu pase vale hasta el {last_day}",
            "Hola, {name}:\n\nEn tu pase tienes {left}. Su último día es el {last_day}, así que todavía hay tiempo para usarlo.",
            "Reservar una clase",
        ),
        Occasion::PassEndsLast => (
            "Tu pase termina el {last_day}",
            "Hola, {name}:\n\nUn recordatorio corto: en tu pase todavía tienes {left}, y su último día es el {last_day}.\n\nSi no puedes venir antes, habla con nosotros.",
            "Reservar una clase",
        ),
        Occasion::BringFriend => (
            "Trae a una amiga o un amigo",
            "Hola, {name}:\n\nQué bueno verte tan seguido. Si conoces a alguien a quien también le gustaría este lugar, invita a esa persona. En tu cuenta hay un enlace para compartir, y ahí dice qué reciben las dos.",
            "Ver tu enlace",
        ),
        Occasion::Review => (
            "¿Qué te parece el estudio?",
            "Hola, {name}:\n\nHas venido mucho últimamente, y nos alegra. ¿Le contarías a otras personas cómo es esto, con tus propias palabras? Ayuda a quienes buscan un estudio.",
            "Escribir una reseña",
        ),
    }
}

/// What a reader can say with one tap. None is about health or a stage of life: whoever wants to tell
/// us can write it.
fn answers(occasion: Occasion, tongue: Language) -> &'static [&'static str] {
    match (occasion, tongue) {
        (Occasion::FirstVisit, Language::English) => &[
            "Time for myself",
            "To feel calmer",
            "To get stronger",
            "To meet people",
            "Something else",
        ],
        (Occasion::FirstVisit, Language::Spanish) => &[
            "Tiempo para mí",
            "Sentirme en calma",
            "Tener más fuerza",
            "Conocer gente",
            "Otra cosa",
        ],
        (Occasion::StayedAway, Language::English) => &[
            "The times do not suit me",
            "I have been busy",
            "The price",
            "It was not for me",
            "Something else",
        ],
        (Occasion::StayedAway, Language::Spanish) => &[
            "Los horarios no me convienen",
            "Tengo mucho que hacer",
            "El precio",
            "No era para mí",
            "Otra cosa",
        ],
        _ => &[],
    }
}

/// In each of these languages that we have words in, and always in the first.
pub(super) fn letters(occasion: Occasion, own: &Locale) -> BTreeMap<String, AutoLetter> {
    let letter = |tongue: Language| {
        let (subject, text, button) = match tongue {
            Language::English => english(occasion),
            Language::Spanish => spanish(occasion),
        };
        let answers = answers(occasion, tongue).iter();
        AutoLetter {
            subject: subject.to_owned().into(),
            text: text.to_owned().into(),
            button: button.to_owned().into(),
            answers: answers.map(|answer| Line::from(*answer)).collect(),
        }
    };
    let (own_words, other) = match language(own) {
        Language::English => (Language::English, ("es", Language::Spanish)),
        Language::Spanish => (Language::Spanish, ("en", Language::English)),
    };
    BTreeMap::from([
        (own.as_str().to_owned(), letter(own_words)),
        (other.0.to_owned(), letter(other.1)),
    ])
}
