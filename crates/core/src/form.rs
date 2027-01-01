//! Forms that clients fill in and sign: waivers, and what an instructor should know before the
//! first visit.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use jiff::{SignedDuration, Timestamp};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::looks::{Words, WordsInLines};

pub const MOST_QUESTIONS: usize = 40;
pub const MOST_OPTIONS: usize = 20;
pub const LONGEST_ANSWER: usize = 2000;
const LONGEST_KEY: usize = 40;
/// Ten years.
pub const LONGEST_VALID_DAYS: u16 = 3650;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FormKind {
    /// Signed with a name.
    Waiver,
    /// Questions before a visit.
    Intake,
}

/// A form in all its languages, as it was put before people.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FormBody {
    /// By language. It must have the company's own.
    pub copy: BTreeMap<String, FormCopy>,
    #[serde(default)]
    #[schemars(length(max = 40))]
    pub questions: Vec<Question>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FormCopy {
    #[schemars(with = "Words<80>")]
    pub title: String,
    /// What is agreed to, or why it is asked.
    #[serde(default)]
    #[schemars(with = "WordsInLines<20_000>")]
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Question {
    /// What the answer is kept under: small letters, digits and `_`.
    #[schemars(length(min = 1, max = 40))]
    pub key: String,
    /// By language, the same ones as the form.
    #[schemars(with = "BTreeMap<String, Words<500>>")]
    pub ask: BTreeMap<String, String>,
    pub kind: QuestionKind,
    #[serde(default)]
    pub required: bool,
    /// Only for those who may see what is sensitive, and the instructor. Not for the front desk.
    #[serde(default)]
    pub sensitive: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "snake_case",
    deny_unknown_fields
)]
pub enum QuestionKind {
    Text,
    YesNo,
    OneOf {
        /// Each by language.
        #[schemars(with = "Vec<BTreeMap<String, Words<200>>>", length(min = 2, max = 20))]
        options: Vec<BTreeMap<String, String>>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "snake_case",
    deny_unknown_fields
)]
pub enum Answer {
    Text {
        #[schemars(length(max = 2000))]
        text: String,
    },
    YesNo {
        yes: bool,
    },
    /// The place of the option in the list, from 0.
    OneOf {
        option: u8,
    },
}

/// By the key of the question. It may tell something about someone's health, so it is never
/// printed, and stored only sealed.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct Answers(pub BTreeMap<String, Answer>);

impl Answers {
    /// With the line ends of every device alike, and no tabs, as they come with pasted text.
    #[must_use]
    pub fn tidied(&self) -> Self {
        let tidy = |answer: &Answer| match answer {
            Answer::Text { text } => Answer::Text {
                text: text.replace("\r\n", "\n").replace('\t', " "),
            },
            Answer::YesNo { .. } | Answer::OneOf { .. } => answer.clone(),
        };
        let answers = self.0.iter();
        Self(answers.map(|(key, one)| (key.clone(), tidy(one))).collect())
    }
}

impl fmt::Debug for Answers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Answers(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrongAnswer {
    Missing,
    DoesNotFit,
}

impl Question {
    fn takes(&self, answer: &Answer) -> bool {
        match (&self.kind, answer) {
            (QuestionKind::Text, Answer::Text { text }) => {
                let is_plain = |letter: char| letter == '\n' || !letter.is_control();
                text.chars().count() <= LONGEST_ANSWER && text.chars().all(is_plain)
            }
            (QuestionKind::YesNo, Answer::YesNo { .. }) => true,
            (QuestionKind::OneOf { options }, Answer::OneOf { option }) => {
                usize::from(*option) < options.len()
            }
            (QuestionKind::Text | QuestionKind::YesNo | QuestionKind::OneOf { .. }, _) => false,
        }
    }

    fn check(&self, answers: &Answers) -> Option<WrongAnswer> {
        match answers.0.get(&self.key) {
            Some(answer) if !self.takes(answer) => Some(WrongAnswer::DoesNotFit),
            Some(Answer::Text { text }) if self.required && text.trim().is_empty() => {
                Some(WrongAnswer::Missing)
            }
            None if self.required => Some(WrongAnswer::Missing),
            Some(_) | None => None,
        }
    }

    fn has_options(&self) -> bool {
        match &self.kind {
            QuestionKind::Text | QuestionKind::YesNo => true,
            QuestionKind::OneOf { options } => (2..=MOST_OPTIONS).contains(&options.len()),
        }
    }

    /// Everything that is said in the languages of the form.
    fn said(&self) -> impl Iterator<Item = &BTreeMap<String, String>> {
        let options = match &self.kind {
            QuestionKind::Text | QuestionKind::YesNo => &[][..],
            QuestionKind::OneOf { options } => options.as_slice(),
        };
        std::iter::once(&self.ask).chain(options)
    }
}

fn is_key(key: &str) -> bool {
    let fits = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_';
    (1..=LONGEST_KEY).contains(&key.len()) && key.bytes().all(fits)
}

impl FormBody {
    /// Whether its questions can be asked: each has its own key, and is said in every language of
    /// the form and in no other.
    pub fn questions_fit(&self) -> bool {
        let mut keys = BTreeSet::new();
        self.questions.len() <= MOST_QUESTIONS
            && self.questions.iter().all(|question| {
                is_key(&question.key)
                    && keys.insert(&question.key)
                    && question.has_options()
                    && question.said().all(|said| said.keys().eq(self.copy.keys()))
            })
    }

    /// Whether every answer is to one of its questions.
    pub fn asks_all(&self, answers: &Answers) -> bool {
        let is_asked = |key: &String| self.questions.iter().any(|one| one.key == *key);
        answers.0.keys().all(is_asked)
    }

    /// What is wrong with the answers, by the key of the question.
    pub fn check(&self, answers: &Answers) -> Vec<(String, WrongAnswer)> {
        let wrong = self.questions.iter().filter_map(|question| {
            let wrong = question.check(answers)?;
            Some((question.key.clone(), wrong))
        });
        wrong.collect()
    }

    /// The answers without those to sensitive questions, and which questions that leaves out.
    pub fn without_sensitive(&self, answers: Answers) -> (Answers, Vec<String>) {
        let hidden = self
            .questions
            .iter()
            .filter(|question| question.sensitive && answers.0.contains_key(&question.key));
        let hidden: Vec<_> = hidden.map(|question| question.key.clone()).collect();
        let mut shown = answers.0;
        shown.retain(|key, _| !hidden.contains(key));
        (Answers(shown), hidden)
    }
}

/// When a form that is signed now has to be signed again. `None` if never.
pub fn expires_at(signed_at: Timestamp, valid_days: Option<u16>) -> Option<Timestamp> {
    let days = i64::from(valid_days?);
    let lasts = SignedDuration::from_hours(days.saturating_mul(24));
    signed_at.checked_add(lasts).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> BTreeMap<String, String> {
        ["en", "es"]
            .into_iter()
            .map(|language| (language.to_owned(), format!("{text} ({language})")))
            .collect()
    }

    fn question(key: &str, kind: QuestionKind) -> Question {
        Question {
            key: key.to_owned(),
            ask: said(key),
            kind,
            required: true,
            sensitive: key == "injury",
        }
    }

    fn body() -> FormBody {
        let copy = FormCopy {
            title: "Before you come".to_owned(),
            text: String::new(),
        };
        let options = vec![said("Never"), said("Often")];
        FormBody {
            copy: BTreeMap::from([("en".to_owned(), copy.clone()), ("es".to_owned(), copy)]),
            questions: vec![
                question("injury", QuestionKind::Text),
                question("photos", QuestionKind::YesNo),
                question("done_before", QuestionKind::OneOf { options }),
            ],
        }
    }

    fn text(text: &str) -> Answer {
        Answer::Text {
            text: text.to_owned(),
        }
    }

    fn answers(injury: Answer, option: u8) -> Answers {
        Answers(BTreeMap::from([
            ("injury".to_owned(), injury),
            ("photos".to_owned(), Answer::YesNo { yes: false }),
            ("done_before".to_owned(), Answer::OneOf { option }),
        ]))
    }

    #[test]
    fn answers_must_fit_their_questions() {
        let check = |answers| body().check(&answers);
        assert_eq!(check(answers(text("A knee"), 1)), []);
        let of = |key: &str, wrong| vec![(key.to_owned(), wrong)];
        let unfit = WrongAnswer::DoesNotFit;
        assert_eq!(
            check(answers(text(" "), 1)),
            of("injury", WrongAnswer::Missing)
        );
        assert_eq!(check(answers(text("A knee"), 2)), of("done_before", unfit));
        assert_eq!(
            check(answers(Answer::YesNo { yes: true }, 0)),
            of("injury", unfit)
        );
    }

    #[test]
    fn nothing_too_long_or_unasked_is_kept() {
        let check = |answers| body().check(&answers);
        let of = |key: &str| vec![(key.to_owned(), WrongAnswer::DoesNotFit)];
        let long = "x".repeat(LONGEST_ANSWER + 1);
        assert_eq!(check(answers(text(&long), 0)), of("injury"));
        assert_eq!(check(answers(text("a\u{7}"), 0)), of("injury"));
        let mut more = answers(text("A knee"), 0);
        more.0.insert("shoe".to_owned(), text("38"));
        assert!(!body().asks_all(&more));
        assert_eq!(check(more), []);
    }

    #[test]
    fn pasted_text_is_tidied() {
        let pasted = answers(text("A knee\r\n\tand a hip"), 0).tidied();
        assert!(body().asks_all(&pasted));
        assert_eq!(body().check(&pasted), []);
        assert_eq!(pasted.0["injury"], text("A knee\n and a hip"));
        assert_eq!(body().check(&Answers::default()).len(), 3);
        let mut relaxed = body();
        for question in &mut relaxed.questions {
            question.required = false;
        }
        assert_eq!(relaxed.check(&Answers::default()), []);
    }

    #[test]
    fn questions_are_said_in_every_language_and_once() {
        assert!(body().questions_fit());
        let changed = |change: fn(&mut FormBody)| {
            let mut body = body();
            change(&mut body);
            body.questions_fit()
        };
        assert!(changed(|body| body.questions.clear()));
        assert!(!changed(|body| body.questions[0].key = "photos".to_owned()));
        assert!(!changed(
            |body| body.questions[0].key = "Any Injury".to_owned()
        ));
        assert!(!changed(|body| body.questions[0].key.clear()));
        assert!(!changed(|body| {
            body.questions[1].ask.remove("es");
        }));
        assert!(!changed(|body| {
            body.copy.remove("es");
        }));
        assert!(!changed(|body| {
            let options = vec![said("Never")];
            body.questions[2].kind = QuestionKind::OneOf { options };
        }));
        assert!(!changed(|body| {
            let options = vec![said("Never"), BTreeMap::new()];
            body.questions[2].kind = QuestionKind::OneOf { options };
        }));
    }

    #[test]
    fn sensitive_answers_can_be_left_out_and_nothing_is_printed() {
        let all = answers(text("A knee"), 1);
        assert_eq!(format!("{all:?}"), "Answers(..)");
        let (shown, hidden) = body().without_sensitive(all);
        assert_eq!(hidden, ["injury"]);
        assert_eq!(
            shown.0.keys().collect::<Vec<_>>(),
            ["done_before", "photos"]
        );
        // One that was not answered is not said to be hidden.
        assert_eq!(body().without_sensitive(Answers::default()).1, [""; 0]);
    }

    #[test]
    fn a_form_is_valid_for_whole_days() {
        let signed: Timestamp = "2027-01-04T09:00:00Z".parse().unwrap();
        assert_eq!(expires_at(signed, None), None);
        let expires = expires_at(signed, Some(365)).unwrap();
        assert_eq!(expires.to_string(), "2028-01-04T09:00:00Z");
    }
}
