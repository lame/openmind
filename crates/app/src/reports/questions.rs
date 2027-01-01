//! What the reports ask of the numbers. Who may see what is settled before, in the live database. So a
//! question can be counted there, or be sent to the copy (`docs/design/32-slow-work.md`).

use jiff::Timestamp;
use openmind_core::books::Check;
use openmind_core::id::{Id, Merchant};
use openmind_ports::apart::{AsksCopy, Numbers, Question};
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::{attendance, people, retention, sales};
use crate::pieces::{Pieces, from_copy};

/// Every question there is.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Asked {
    Attendance(attendance::HowMany),
    Retention(retention::WhoStays),
    RetentionSums(retention::Sums),
    Sales(sales::WhatSold),
    People(people::WhoIs),
    Orders(sales::WhichOrders),
    Books(Books),
}

pub(crate) trait Counted: Clone + Into<Asked> {
    type Answer: Serialize + DeserializeOwned;

    /// Reads nothing but the numbers, so the copy can do it too.
    fn count(
        &self,
        numbers: &dyn Numbers,
        pieces: Option<&Pieces>,
    ) -> Result<Self::Answer, DbFault>;

    /// The answer came from the copy, which had everything until then.
    fn stood_at(_answer: &mut Self::Answer, _until: Timestamp) {}
}

/// From the copy if it can be asked, and otherwise from here.
pub(crate) fn ask<Q: Counted>(
    asked: &Q,
    repos: &dyn Repos,
    pieces: Option<&Pieces>,
) -> Result<Q::Answer, DbFault> {
    if let Some(said) = from_copy(pieces, &question(asked)?)? {
        // A copy of another release may answer in another way.
        if let Ok(mut answer) = serde_json::from_str(&said.answer) {
            Q::stood_at(&mut answer, said.until);
            return Ok(answer);
        }
    }
    asked.count(repos.numbers(), pieces)
}

/// From the copy alone. `None`: it cannot be asked now.
pub(crate) async fn ask_copy<Q: Counted>(
    asked: &Q,
    copy: &dyn AsksCopy,
) -> Result<Option<Q::Answer>, DbFault> {
    let said = copy.ask(&question(asked)?).await;
    let answer = said.and_then(|said| {
        let mut answer = serde_json::from_str(&said.answer).ok()?;
        Q::stood_at(&mut answer, said.until);
        Some(answer)
    });
    Ok(answer)
}

fn question<Q: Counted>(asked: &Q) -> Result<Question, DbFault> {
    let question = serde_json::to_string(&asked.clone().into());
    question.map(Question).map_err(|_| DbFault::TooLarge)
}

/// What the copy says to a question, read in rounds like any other answer.
pub fn answer(
    question: &Question,
    numbers: &dyn Numbers,
    pieces: &Pieces,
) -> Result<String, DbFault> {
    const WRONG: DbFault = DbFault::Corrupt { column: "question" };
    let pieces = Some(pieces);
    match serde_json::from_str(&question.0).map_err(|_| WRONG)? {
        Asked::Attendance(asked) => said(&asked, numbers, pieces),
        Asked::Retention(asked) => said(&asked, numbers, pieces),
        Asked::RetentionSums(asked) => said(&asked, numbers, pieces),
        Asked::Sales(asked) => said(&asked, numbers, pieces),
        Asked::People(asked) => said(&asked, numbers, pieces),
        Asked::Orders(asked) => said(&asked, numbers, pieces),
        Asked::Books(asked) => said(&asked, numbers, pieces),
    }
}

fn said<Q: Counted>(
    asked: &Q,
    numbers: &dyn Numbers,
    pieces: Option<&Pieces>,
) -> Result<String, DbFault> {
    let answer = asked.count(numbers, pieces)?;
    serde_json::to_string(&answer).map_err(|_| DbFault::TooLarge)
}

/// All the books of a merchant, counted a second time.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Books {
    pub merchant: Id<Merchant>,
}

impl From<Books> for Asked {
    fn from(asked: Books) -> Self {
        Self::Books(asked)
    }
}

impl Counted for Books {
    type Answer = Compared;

    fn count(&self, numbers: &dyn Numbers, _: Option<&Pieces>) -> Result<Compared, DbFault> {
        Ok(Compared {
            checks: numbers.compare_books(&self.merchant)?,
            stood_at: None,
        })
    }

    fn stood_at(answer: &mut Compared, until: Timestamp) {
        answer.stood_at = Some(until);
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Compared {
    pub checks: Vec<Check>,
    /// `None`: they were counted in the live database just now.
    pub stood_at: Option<Timestamp>,
}
