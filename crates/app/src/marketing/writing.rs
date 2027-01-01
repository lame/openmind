//! Writes an email to a client, whether it is the real one or a test of it.

use jiff::civil::Date;
use openmind_contract::auto_emails::AutoLetter;
use openmind_contract::campaigns::CampaignLetter;
use openmind_core::auto_email::{AutoOffer, LAST_DAY, Occasion, VISITS_LEFT};
use openmind_core::campaign::for_person;
use openmind_core::locale::Locale;
use openmind_core::mail_page::{MailPage, MailPicture};

use crate::marketing::sending::EndOfLetter;
use crate::telling::dates;
use crate::words::{self, WhyAnEmail};

/// An email as it is written, with its subject and its two forms.
#[derive(Clone, Debug)]
pub(super) struct Written {
    pub subject: String,
    pub text: String,
    pub html: Option<String>,
}

/// What an email to a group says, in the language chosen for it.
#[derive(Clone, Copy, Debug)]
pub(super) struct CampaignFacts<'a> {
    pub letter: &'a CampaignLetter,
    pub language: &'a Locale,
    pub given: &'a str,
    pub ending: &'a EndOfLetter,
    pub stop: &'a str,
    pub pictures: &'a [MailPicture],
    pub is_test: bool,
}

/// What is left on a pass, for the words of an automatic email.
#[derive(Clone, Copy, Debug)]
pub(super) struct PassValues {
    pub visits_left: Option<u32>,
    pub ends_on: Date,
}

/// What an automatic email says, in the language chosen for it.
#[derive(Clone, Copy, Debug)]
pub(super) struct AutoFacts<'a> {
    pub letter: &'a AutoLetter,
    pub language: &'a Locale,
    pub given: &'a str,
    pub ending: &'a EndOfLetter,
    pub stop: &'a str,
    pub pause: &'a str,
    pub pictures: &'a [MailPicture],
    pub pass: Option<&'a PassValues>,
    pub offer: Option<&'a AutoOffer>,
    pub occasion: Occasion,
    pub link: Option<&'a str>,
    pub origin: &'a str,
    pub page: &'a str,
    pub others: &'a [Locale],
    pub is_test: bool,
}

pub(super) fn campaign(facts: CampaignFacts<'_>) -> Written {
    let CampaignFacts {
        letter,
        language,
        given,
        ending,
        stop,
        pictures,
        is_test,
    } = facts;
    let why = WhyAnEmail {
        agreed: true,
        stop,
        pause: None,
    };
    let end = words::end_of_marketing(language, ending, &why);
    let subject = for_person(letter.subject.as_typed(), given);
    let body = for_person(letter.text.as_typed(), given);
    let (subject, before) = if is_test {
        let note = words::test_note(language, false);
        (
            words::test_subject(language, &subject),
            format!("{note}\n\n"),
        )
    } else {
        (subject, String::new())
    };
    let page = MailPage {
        language,
        subject: &subject,
        before: &before,
        words: &body,
        after: &end,
        pictures,
    };
    let (text, html) = (page.text(), page.html());
    Written {
        subject,
        text,
        html,
    }
}

pub(super) fn automatic(facts: AutoFacts<'_>) -> Written {
    let AutoFacts {
        letter,
        language,
        given,
        ending,
        stop,
        pause,
        pictures,
        pass,
        offer,
        occasion,
        link,
        origin,
        page,
        others,
        is_test,
    } = facts;
    let why = WhyAnEmail {
        agreed: occasion.needs_a_yes(),
        stop,
        pause: occasion.misses_them().then_some(pause),
    };
    let end = words::end_of_marketing(language, ending, &why);
    let filled = |text: &str| fill(text, given, pass, language);
    let others_line = words::in_another_language(others, page);
    let more = more(letter, offer, language, page);
    let subject = filled(letter.subject.as_typed());
    let (subject, before) = if is_test {
        let note = words::test_note(language, true);
        let before = format!("{note}\n\n{others_line}");
        (words::test_subject(language, &subject), before)
    } else {
        (subject, others_line)
    };
    let link = button((occasion, link), origin, page);
    let body = filled(letter.text.as_typed());
    let after = format!("{}: {link}\n\n{more}{end}", letter.button);
    let page = MailPage {
        language,
        subject: &subject,
        before: &before,
        words: &body,
        after: &after,
        pictures,
    };
    let (text, html) = (page.text(), page.html());
    Written {
        subject,
        text,
        html,
    }
}

fn button((occasion, link): (Occasion, Option<&str>), origin: &str, page: &str) -> String {
    match occasion {
        Occasion::FirstVisit
        | Occasion::StayedAway
        | Occasion::PassEndsSoon
        | Occasion::PassEndsLast => format!("{origin}/"),
        Occasion::FreeClass => page.to_owned(),
        Occasion::BringFriend => format!("{origin}/account"),
        Occasion::Review => link.unwrap_or_default().to_owned(),
    }
}

fn more(letter: &AutoLetter, offer: Option<&AutoOffer>, language: &Locale, page: &str) -> String {
    let days = match offer {
        Some(AutoOffer::MoreDays { days }) => Some(*days),
        Some(AutoOffer::FreeClass { .. }) | None => None,
    };
    let asks = (!letter.answers.is_empty()).then(|| words::answer_here(language));
    let gives = days.map(|days| words::more_days_here(language, days));
    let lines = asks.map(str::to_owned).into_iter().chain(gives);
    lines.fold(String::new(), |all, line| {
        format!("{all}{line}: {page}\n\n")
    })
}

fn fill(text: &str, given_name: &str, pass: Option<&PassValues>, language: &Locale) -> String {
    let text = for_person(text, given_name);
    let Some(pass) = pass else {
        return text;
    };
    text.replace(VISITS_LEFT, &words::visits_left(language, pass.visits_left))
        .replace(LAST_DAY, &dates::day(pass.ends_on, language))
}
