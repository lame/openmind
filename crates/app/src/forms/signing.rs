//! Filling forms in, and who may read what was said. Answers are stored sealed. Programs and agents
//! can neither sign nor read them.

use std::collections::BTreeMap;

use jiff::SignedDuration;
use openmind_contract::forms::{
    ClientForms, FilledForm, FormSigned, FormToSign, GetClientForm, GetMyForm, ListClientForms,
    ListMyForms, MissingForm, MyForms, NotePaperForm, SignForm, SignedForm,
};
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::Need;
use openmind_core::form::{Answers, FormBody, FormKind, WrongAnswer, expires_at};
use openmind_core::id::{ClientForm, FormAnswer, Id, Person, Studio};
use openmind_core::keys::Purpose;
use openmind_core::secret::Secret;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::directory::Presence;
use openmind_ports::repos::forms::{AnswerRow, EditionRow, SignedHow, SignedRow};
use openmind_ports::repos::{DomainEvent, Repos};

use super::form;
use super::scans::{Side, listed};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::booking::{sees_who_comes, works_the_desk};
use crate::family::on_behalf_of;
use crate::form::{Form, too_many};
use crate::notes::reader;
use crate::people::known;
use crate::plan::setting;

/// What a list of signed forms shows.
pub(crate) const MOST_SIGNED: u32 = 100;
const MOST_A_DAY: usize = 20;
const DAY: SignedDuration = SignedDuration::from_hours(24);

pub(crate) fn titles(body: &FormBody) -> BTreeMap<String, String> {
    let copy = body.copy.iter();
    copy.map(|(language, copy)| (language.clone(), copy.title.clone()))
        .collect()
}

pub(crate) fn is_on_paper(row: &AnswerRow) -> bool {
    match row.how {
        SignedHow::Here(_) => false,
        SignedHow::OnPaper(_) => true,
    }
}

fn signed_forms(
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Vec<SignedForm>, Stop> {
    let rows = repos.forms().signed_by(person, MOST_SIGNED)?.into_iter();
    let items = rows.map(|row| SignedForm {
        title: titles(&row.body),
        kind: row.kind,
        on_paper: is_on_paper(&row.answer),
        counts: row.is_current && row.answer.expires_at.is_none_or(|end| end > ask.now),
        pages: row.pages,
        form_answer_id: row.answer.id,
        form_id: row.answer.form,
        signed_at: row.answer.signed_at,
        expires_at: row.answer.expires_at,
    });
    Ok(items.collect())
}

/// What they still have to sign before what they have booked.
pub(crate) fn missing(
    person: &Id<Person>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Vec<MissingForm>, DbFault> {
    let asked = repos.forms().asked_of(person, ask.now)?.into_iter();
    let forms = asked.map(|row| MissingForm {
        title: titles(&row.edition.body),
        form_id: row.edition.form,
        edition: row.edition.edition,
        kind: row.kind,
        before: row.before,
    });
    Ok(forms.collect())
}

impl Query for ListMyForms {
    type Answer = MyForms;
    const FACTS: Facts = Facts {
        name: "list_my_forms",
        path: "/api/v1/me/forms",
        title: "My forms",
        description: "What the person who asks, or someone they look after, still has to fill in before what they have booked, and what they have signed.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self::default()
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MyForms, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        let asked = repos.forms().asked_of(&person, ask.now)?.into_iter();
        let to_sign = asked.map(|row| FormToSign {
            form_id: row.edition.form,
            edition: row.edition.edition,
            kind: row.kind,
            content: row.edition.body,
            before: row.before,
        });
        Ok(MyForms {
            to_sign: to_sign.collect(),
            signed: signed_forms(&person, repos, ask)?,
        })
    }
}

/// The edition that is asked for now, if it is the one that was read.
pub(crate) fn current(
    id: &Id<ClientForm>,
    read: u32,
    repos: &dyn Repos,
) -> Result<(FormKind, EditionRow), Stop> {
    let row = form(id, repos)?;
    let published = row.published.ok_or(ProblemCode::NotFound)?;
    if published.edition != read {
        return Err(ProblemCode::ChangedMeanwhile.into());
    }
    let edition = repos.forms().edition(id, read)?;
    Ok((row.kind, edition.ok_or(ProblemCode::NotFound)?))
}

pub(crate) fn check_active(person: &Id<Person>, repos: &dyn Repos) -> Result<(), Stop> {
    if known(person, repos)?.presence == Presence::Active {
        Ok(())
    } else {
        Err(ProblemCode::NotFound.into())
    }
}

/// Nobody has a reason to fill in forms all day.
fn check_pace(person: &Id<Person>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let since = ask.now.checked_sub(DAY).unwrap_or(ask.now);
    if repos.forms().count_signed(person, since)? >= MOST_A_DAY {
        return Err(too_many(DAY));
    }
    Ok(())
}

fn check_answers(body: &FormBody, answers: &Answers) -> Result<(), Refusal> {
    // Not said which, because an answer may stand where the key belongs.
    if !body.asks_all(answers) {
        return Err(Refusal::wrong("answers"));
    }
    let wrong = body.check(answers).into_iter().map(|(key, wrong)| {
        let code = match wrong {
            WrongAnswer::Missing => FieldCode::Missing,
            WrongAnswer::DoesNotFit => FieldCode::WrongForm,
        };
        (format!("answers.{key}"), code)
    });
    let wrong: Vec<_> = wrong.collect();
    if wrong.is_empty() {
        return Ok(());
    }
    let fields = wrong.iter().map(|(field, code)| (field.as_str(), *code));
    Err(Refusal::fields(&fields.collect::<Vec<_>>()))
}

/// Also if all of it was left empty, which is not the same as nothing being asked.
fn sealed(
    answers: &Answers,
    body: &FormBody,
    id: &Id<FormAnswer>,
    ask: &Ask<'_>,
) -> Result<Option<String>, DbFault> {
    if body.questions.is_empty() {
        return Ok(None);
    }
    let plain = serde_json::to_string(answers).map_err(|_| DbFault::TooLarge)?;
    let root = &ask.secrets.root;
    let sealed = root.seal(
        Purpose::FormAnswers,
        id.as_str(),
        &Secret::new(plain),
        ask.random(),
    );
    sealed.map(Some).map_err(|_| DbFault::TooLarge)
}

fn opened(row: &AnswerRow, ask: &Ask<'_>) -> Result<Option<Answers>, DbFault> {
    let Some(sealed) = &row.answers else {
        return Ok(None);
    };
    let column = "answers_sealed";
    let root = &ask.secrets.root;
    let plain = root
        .open(Purpose::FormAnswers, row.id.as_str(), sealed)
        .map_err(|_| DbFault::Corrupt { column })?;
    let read = serde_json::from_str(plain.reveal());
    read.map(Some).map_err(|_| DbFault::Corrupt { column })
}

pub(crate) fn add(row: &AnswerRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    repos.forms().add_answer(row)?;
    let event = DomainEvent::FormSigned {
        person: row.person.clone(),
        form: row.form.clone(),
    };
    repos.events().add(&event, ask.actor, ask.now)
}

fn keep(row: AnswerRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FormSigned, Stop> {
    add(&row, repos, ask)?;
    Ok(FormSigned {
        form_answer_id: row.id,
    })
}

impl Command for SignForm {
    type Done = FormSigned;
    const FACTS: Facts = Facts {
        name: "sign_form",
        path: "/api/v1/me/forms/sign",
        title: "Fill in a form",
        description: "Keeps the answers of the person who asks, or of someone they look after, and their name under a waiver. Sensitive answers are only for the instructor and for staff who may see them.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            person_id: None,
            form_id: Id::example(1),
            edition: 1,
            answers: Answers::default(),
            signed_name: "Alex Example".into(),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_person(self.person_id.as_ref(), repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FormSigned, Stop> {
        let person = on_behalf_of(self.person_id.as_ref(), repos, ask)?;
        let (kind, edition) = current(&self.form_id, self.edition, repos)?;
        check_active(&person, repos)?;
        let answers = self.answers.tidied();
        check_answers(&edition.body, &answers)?;
        let mut form = Form::default();
        let name = form.words("signed_name", &self.signed_name);
        if kind == FormKind::Waiver {
            form.must_be_there("signed_name", &name);
        }
        form.finish()?;
        check_pace(&person, repos, ask)?;
        let id = ask.new_id()?;
        let row = AnswerRow {
            answers: sealed(&answers, &edition.body, &id, ask)?,
            id,
            form: edition.form,
            edition: edition.edition,
            person,
            how: SignedHow::Here(ask.person()?.clone()),
            signed_name: Some(name).filter(|name| !name.is_empty()),
            signed_at: ask.now,
            expires_at: expires_at(ask.now, edition.valid_days),
        };
        keep(row, repos, ask)
    }
}

fn filled(
    row: SignedRow,
    (side, sees): (Side<'_>, Sees),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<FilledForm, Stop> {
    let (pages, pages_hidden) = listed(&row, sees, side, repos)?;
    let answers = opened(&row.answer, ask)?;
    let (answers, hidden) = match (answers, sees) {
        (Some(answers), Sees::NotSensitive) => {
            let (shown, hidden) = row.body.without_sensitive(answers);
            (Some(shown), hidden)
        }
        (answers, Sees::NotSensitive | Sees::Everything) => (answers, Vec::new()),
    };
    let by_guardian = match &row.answer.how {
        SignedHow::Here(signer) => *signer != row.answer.person,
        SignedHow::OnPaper(_) => false,
    };
    Ok(FilledForm {
        on_paper: is_on_paper(&row.answer),
        kind: row.kind,
        content: row.body,
        answers,
        hidden,
        signed_name: row.answer.signed_name,
        by_guardian,
        pages,
        pages_hidden,
        signed_at: row.answer.signed_at,
    })
}

pub(crate) fn signed(id: &Id<FormAnswer>, repos: &dyn Repos) -> Result<SignedRow, Stop> {
    Ok(repos.forms().signed(id)?.ok_or(ProblemCode::NotFound)?)
}

impl Query for GetMyForm {
    type Answer = FilledForm;
    const FACTS: Facts = Facts {
        name: "get_my_form",
        path: "/api/v1/me/forms/one",
        title: "A form I signed",
        description: "A form as the person who asks, or someone they look after, filled it in. A guardian sees sensitive answers only if they gave them, and no scan with a health question.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    const RULED_BY: RuledBy = RuledBy::Family;

    fn example() -> Self {
        Self {
            form_answer_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.forms().signed(&self.form_answer_id)?;
        about::of_owner(row.map(|row| row.answer.person), repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FilledForm, Stop> {
        let row = signed(&self.form_answer_id, repos)?;
        let sees = sees_own(&row.answer, repos, ask)?;
        filled(row, (Side::Themselves, sees), repos, ask)
    }
}

/// What someone reads of a form of their own, or of someone they look after.
pub(crate) fn sees_own(row: &AnswerRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Sees, Stop> {
    on_behalf_of(Some(&row.person), repos, ask)?;
    // Staff can make anyone a guardian, so that alone opens nothing sensitive.
    let caller = ask.person()?;
    let is_theirs = row.person == *caller || row.how == SignedHow::Here(caller.clone());
    Ok(if is_theirs {
        Sees::Everything
    } else {
        Sees::NotSensitive
    })
}

/// What of the answers someone who works here may read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sees {
    Everything,
    NotSensitive,
}

/// Instructors read what their own clients said, from the booking until a day after the visit.
pub(crate) fn sees(
    client: &Id<Person>,
    studio: &Id<Studio>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Sees, Stop> {
    let reader = reader(client, studio, repos, ask)?;
    Ok(if reader.may_read_sensitive() {
        Sees::Everything
    } else {
        Sees::NotSensitive
    })
}

impl Query for ListClientForms {
    type Answer = ClientForms;
    const FACTS: Facts = Facts {
        name: "list_client_forms",
        path: "/api/v1/people/forms",
        title: "The forms of a client",
        description: "Which forms a client has signed, and which are missing for what they have booked. Without the answers. Instructors see those of the people in their own sessions.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        about::of_visitor(Some(&self.person_id), &self.studio_id, repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<ClientForms, Stop> {
        setting(&self.studio_id, repos, ask)?;
        sees(&self.person_id, &self.studio_id, repos, ask)?;
        let person = known(&self.person_id, repos)?.id;
        Ok(ClientForms {
            missing: missing(&person, repos, ask)?,
            signed: signed_forms(&person, repos, ask)?,
        })
    }
}

impl Query for GetClientForm {
    type Answer = FilledForm;
    const FACTS: Facts = Facts {
        name: "get_client_form",
        path: "/api/v1/people/forms/one",
        title: "A form a client signed",
        description: "A form as a client filled it in. Sensitive answers are only for the instructor of what they booked, and for staff who may see them.",
        from: CalledFrom::OwnPages,
        scope: None,
    };

    const RULED_BY: RuledBy = RuledBy::Hidden;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            form_answer_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_who_comes(&self.studio_id)
    }

    fn about(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<About, Stop> {
        let row = repos.forms().signed(&self.form_answer_id)?;
        let client = row.map(|row| row.answer.person);
        about::of_visitor(client.as_ref(), &self.studio_id, repos, ask)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FilledForm, Stop> {
        setting(&self.studio_id, repos, ask)?;
        let row = signed(&self.form_answer_id, repos)?;
        let sees = sees(&row.answer.person, &self.studio_id, repos, ask)?;
        filled(row, (Side::Staff(&self.studio_id), sees), repos, ask)
    }
}

impl Command for NotePaperForm {
    type Done = FormSigned;
    const FACTS: Facts = Facts {
        name: "note_paper_form",
        path: "/api/v1/people/forms/on-paper",
        title: "Note a form signed on paper",
        description: "Notes that the desk saw this form signed on paper, so the client is not asked for it again. Its scan is missing until someone adds it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Change;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            form_id: Id::example(1),
            edition: 1,
        }
    }

    fn needs(&self) -> Need {
        works_the_desk(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<FormSigned, Stop> {
        setting(&self.studio_id, repos, ask)?;
        check_active(&self.person_id, repos)?;
        let (_, edition) = current(&self.form_id, self.edition, repos)?;
        keep(paper(edition, self.person_id.clone(), ask)?, repos, ask)
    }
}

/// A form that whoever asks saw signed on paper.
pub(crate) fn paper(
    edition: EditionRow,
    person: Id<Person>,
    ask: &Ask<'_>,
) -> Result<AnswerRow, Stop> {
    Ok(AnswerRow {
        id: ask.new_id()?,
        form: edition.form,
        edition: edition.edition,
        person,
        how: SignedHow::OnPaper(ask.person()?.clone()),
        answers: None,
        signed_name: None,
        signed_at: ask.now,
        expires_at: expires_at(ask.now, edition.valid_days),
    })
}
