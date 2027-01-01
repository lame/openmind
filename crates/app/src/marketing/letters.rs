//! The page behind an email that sent itself: its reader answers, takes what it offers, or chooses
//! another language. It works without signing in, so it names nobody and does nothing on its own.

use openmind_contract::typed::Line;
use std::collections::BTreeMap;

use openmind_contract::auto_emails::{
    AnswerInfo, AnswerLetter, Answers, AutoLetter, LetterGives, LetterOffer, LetterPage,
    ListAnswers, LookAtLetter, SetLetterLanguage, TakeOffer,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{Need, Permission};
use openmind_core::auto_email::{AutoOffer, can_answer, days_from, offer_until, read_page_token};
use openmind_core::campaign::{in_language, is_same_tongue};
use openmind_core::id::Id;
use openmind_core::locale::Locale;
use openmind_core::pass::{PassSource, PassState};
use openmind_ports::database::DbFault;
use openmind_ports::repos::auto_emails::{AutoEmailToOne, Promise};
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::passes::NamedPass;
use openmind_ports::repos::places::StudioRow;
use openmind_ports::repos::{DomainEvent, Repos};

use super::auto_emails::{check_all_live, setting};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::company::languages;
use crate::form::Form;
use crate::passes::office::{give, set_end};
use crate::passes::worth::{earliest_today, state_shown};
use crate::people::known;
use crate::products::product;

/// Not a real one, because those are made for one email.
const MADE_UP: &str = "aem_00000000010000000000000000.x";

/// An email that went out, by the link in it.
struct Opened {
    one: AutoEmailToOne,
    studio: StudioRow,
    /// What its reader is written to in.
    language: Option<Locale>,
}

fn open(token: &str, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Opened, Stop> {
    let id = read_page_token(&ask.secrets.root, token).ok_or(ProblemCode::NotFound)?;
    let one = repos.auto_emails().get(&id)?;
    let one = one.filter(|one| one.first_sent_at.is_some());
    let one = one.ok_or(ProblemCode::NotFound)?;
    let is_here = known(&one.person, repos)?.presence == Presence::Active;
    let mut studios = repos.places().studios()?.into_iter();
    let studio = studios.find(|studio| is_here && studio.id == one.studio);
    let mailbox = repos.people().mailbox(&one.person)?;
    Ok(Opened {
        one,
        studio: studio.ok_or(ProblemCode::NotFound)?,
        language: mailbox.and_then(|mailbox| mailbox.language),
    })
}

impl Opened {
    /// The email as the studio has it now.
    fn letters(&self, repos: &dyn Repos) -> Result<BTreeMap<String, AutoLetter>, Stop> {
        let rows = repos.auto_emails().settings()?;
        Ok(setting((&self.studio.id, self.one.occasion), &rows, repos)?.letters)
    }

    fn can_answer(&self, ask: &Ask<'_>) -> bool {
        can_answer(self.one.on, self.studio.time_zone.day(ask.now))
    }

    /// Whether a free class can still be taken. More time can be, as long as the pass is good.
    fn is_in_time(&self, ask: &Ask<'_>) -> bool {
        self.studio.time_zone.day(ask.now) <= offer_until(self.one.on)
    }

    /// The pass it is about, if it is one that can last longer. One of a membership follows that.
    fn pass(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Option<NamedPass>, DbFault> {
        let Some(id) = &self.one.pass else {
            return Ok(None);
        };
        let today = earliest_today(repos, ask.now)?;
        let is_good = |pass: &NamedPass| {
            !pass.followed
                && pass.facts.source != PassSource::Membership
                && state_shown(&pass.facts, today) == PassState::Active
        };
        Ok(repos.passes().get(id)?.filter(is_good))
    }

    /// `None` when there is nothing to take, or not any more.
    fn offer(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Option<LetterOffer>, DbFault> {
        let Some(Promise { offer, is_taken }) = repos.auto_emails().promise(&self.one)? else {
            return Ok(None);
        };
        let gives = match offer {
            AutoOffer::FreeClass { product_id } => {
                let mut all = repos.products().all()?.into_iter();
                let gift = all.find(|row| row.id == product_id);
                let gift = gift.filter(|_| is_taken || self.is_in_time(ask));
                gift.map(|row| LetterGives::FreeClass {
                    name: row
                        .copy
                        .into_iter()
                        .map(|(name, copy)| (name, copy.name.into_typed()))
                        .collect(),
                    until: offer_until(self.one.on),
                })
            }
            AutoOffer::MoreDays { days } => {
                let pass = self.pass(repos, ask)?;
                let ends_on = pass.and_then(|pass| pass.facts.window.until());
                ends_on.map(|ends_on| LetterGives::MoreDays { days, ends_on })
            }
        };
        Ok(gives.map(|gives| LetterOffer { gives, is_taken }))
    }
}

/// The one of these languages that comes next to it.
fn nearest(language: Option<&Locale>, all: &[Locale]) -> Option<String> {
    let exactly = all.iter().find(|one| Some(*one) == language);
    let nearly = |own: &Locale| all.iter().find(|one| is_same_tongue(own.as_str(), one));
    let found = exactly.or_else(|| language.and_then(nearly));
    found.map(|one| one.as_str().to_owned())
}

impl Query for LookAtLetter {
    type Answer = LetterPage;
    const FACTS: Facts = Facts {
        name: "look_at_letter",
        path: "/api/v1/letters/look",
        title: "The page behind an email",
        description: "What the reader of an email that sent itself can answer, take or change, with the link in that email. It works without signing in and names nobody.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    fn example() -> Self {
        Self {
            token: MADE_UP.to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<LetterPage, Stop> {
        let opened = open(&self.token, repos, ask)?;
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let own = company.default_locale;
        let mut letters = opened.letters(repos)?;
        let read = opened.language.as_ref();
        let name = in_language(&letters, read, &own).map(|(name, _)| name.to_owned());
        let letter = name.as_ref().and_then(|name| letters.remove(name));
        let letter = letter.filter(|_| opened.can_answer(ask));
        let languages = languages(repos)?;
        Ok(LetterPage {
            occasion: opened.one.occasion,
            language: nearest(read, &languages).unwrap_or_else(|| own.as_str().to_owned()),
            answers_in: name.unwrap_or_else(|| own.as_str().to_owned()),
            languages: languages
                .iter()
                .map(|one| one.as_str().to_owned())
                .collect(),
            answers: letter.map_or_else(Vec::new, |letter| {
                let answers = letter.answers.into_iter();
                answers.map(Line::into_typed).collect()
            }),
            is_answered: repos.auto_emails().is_answered(&opened.one.id)?,
            offer: opened.offer(repos, ask)?,
            studio_name: opened.studio.name,
        })
    }
}

/// The same answer in the words of the company, so that all who gave it count as one.
fn for_the_studio(
    answer: &str,
    letters: &BTreeMap<String, AutoLetter>,
    (reader, company): (Option<&Locale>, &Locale),
) -> Option<String> {
    // Theirs first: another language may use the same word for something else.
    let theirs = in_language(letters, reader, company).map(|(_, letter)| letter);
    let mut all = theirs.into_iter().chain(letters.values());
    let place = all.find_map(|letter| {
        letter
            .answers
            .iter()
            .position(|one| one.as_typed() == answer)
    })?;
    let (_, own) = in_language(letters, None, company)?;
    let own = own.answers.get(place)?;
    Some(own.as_typed().to_owned())
}

impl Command for AnswerLetter {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "answer_letter",
        path: "/api/v1/letters/answer",
        title: "Answer an email",
        description: "Gives one of the answers on the page behind an email, with a few words if they want. The studio reads it. Another answer to the same email replaces it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            token: MADE_UP.to_owned(),
            answer: "Time for myself".to_owned(),
            note: String::new().into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let opened = open(&self.token, repos, ask)?;
        if !opened.can_answer(ask) {
            return Err(ProblemCode::WrongMoment.into());
        }
        let company = repos.company().get()?.ok_or(ProblemCode::NotSetUp)?;
        let letters = opened.letters(repos)?;
        let answer = for_the_studio(
            &self.answer,
            &letters,
            (opened.language.as_ref(), &company.default_locale),
        );
        let mut form = Form::default();
        form.check("answer", answer.is_some());
        let note = form.words("note", &self.note);
        form.finish()?;
        let note = Some(note.as_str()).filter(|note| !note.is_empty());
        let email = opened.one.id;
        let answer = answer.unwrap_or_default();
        repos.auto_emails().answer(&email, &answer, note, ask.now)?;
        let event = DomainEvent::AutoEmailAnswered { email };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

/// Nothing is given away while the old system still says who has what.
fn check_live(studio: &StudioRow, repos: &dyn Repos) -> Result<(), Stop> {
    let rules = repos.places().rules(&studio.id)?;
    let rules = rules.ok_or(ProblemCode::NotLive)?;
    check_all_live(&rules.merchant, repos)
}

impl Command for TakeOffer {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "take_letter_offer",
        path: "/api/v1/letters/take",
        title: "Take what an email offers",
        description: "Takes the free class or the longer pass that an email offers, for whoever it was sent to. Each can be taken once: a free class for 30 days, more time while the pass is good. Only the person the email went to gets it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            token: MADE_UP.to_owned(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let opened = open(&self.token, repos, ask)?;
        let promise = repos.auto_emails().promise(&opened.one)?;
        let Promise { offer, is_taken } = promise.ok_or(ProblemCode::NotFound)?;
        if is_taken {
            // They pressed twice, or opened the email again.
            return Ok(Done {});
        }
        check_live(&opened.studio, repos)?;
        match offer {
            AutoOffer::FreeClass { product_id } => {
                if !opened.is_in_time(ask) {
                    return Err(ProblemCode::WrongMoment.into());
                }
                let gift = product(&product_id, repos)?;
                give(opened.one.person.clone(), gift, repos, ask)?;
            }
            AutoOffer::MoreDays { days } => {
                let pass = opened.pass(repos, ask)?;
                let until = pass.as_ref().and_then(|pass| pass.facts.window.until());
                let (pass, until) = pass.zip(until).ok_or(ProblemCode::WrongMoment)?;
                set_end(pass, days_from(until, i32::from(days)), repos, ask)?;
            }
        }
        repos.auto_emails().take(&opened.one.id, ask.now)?;
        Ok(Done {})
    }
}

impl Command for SetLetterLanguage {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_letter_language",
        path: "/api/v1/letters/language",
        title: "Get emails in another language",
        description: "Says in which language the reader of an email wants all emails from now on, with the link in that email. It works without signing in.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            token: MADE_UP.to_owned(),
            language: "es".into(),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let person = open(&self.token, repos, ask)?.one.person;
        let mut spoken = languages(repos)?.into_iter();
        let chosen = spoken.find(|one| one.as_str() == self.language.as_typed().trim());
        let mut form = Form::default();
        form.check("language", chosen.is_some());
        form.finish()?;
        let chosen = chosen.ok_or(ProblemCode::NotFound)?;
        repos.people().set_language(&person, &chosen, ask.now)?;
        let event = DomainEvent::PersonChanged { person };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

impl Query for ListAnswers {
    type Answer = Answers;
    const FACTS: Facts = Facts {
        name: "list_answers",
        path: "/api/v1/people/answers",
        title: "What a client answered to emails",
        description: "The answers of one client to the emails that send themselves, with what they added.",
        from: CalledFrom::OwnPages,
        // Someone may write anything there, so it stays with the people who work here.
        scope: None,
    };

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::CanSomewhere(Permission::PeopleView)
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<Answers, Stop> {
        known(&self.person_id, repos)?;
        let rows = repos.auto_emails().answers_of(&self.person_id)?;
        let items = rows.into_iter().map(|row| AnswerInfo {
            occasion: row.occasion,
            answer: row.answer,
            note: row.note,
            at: row.at,
        });
        Ok(Answers {
            items: items.collect(),
        })
    }
}
