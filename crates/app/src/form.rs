//! Reads what a person typed, and gathers every wrong field, so a form can show them together.

use std::str::FromStr;

use jiff::SignedDuration;
use openmind_contract::problem::{FieldCode, Param, ProblemCode};

use crate::action::{Refusal, Stop};

/// Of a company, a studio, a room or a class.
pub const LONGEST_NAME: usize = 80;

/// Try again later, `within` at the longest.
pub fn too_many(within: SignedDuration) -> Stop {
    let mut refusal: Refusal = ProblemCode::TooManyRequests.into();
    let minutes = Param::Number(within.as_mins());
    refusal.params.insert("minutes".to_owned(), minutes);
    refusal.into()
}

/// Such as `#336699`.
pub fn is_color(text: &str) -> bool {
    text.strip_prefix('#')
        .is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

#[derive(Debug, Default)]
pub struct Form(Vec<(&'static str, FieldCode)>);

impl Form {
    /// A text that must be there.
    pub fn text(&mut self, field: &'static str, typed: &str, longest: usize) -> String {
        let text = self.maybe_text(field, typed, longest);
        if text.is_empty() {
            self.0.push((field, FieldCode::Missing));
        }
        text
    }

    /// A text that may be empty.
    pub fn maybe_text(&mut self, field: &'static str, typed: &str, longest: usize) -> String {
        let text = typed.trim();
        if text.chars().count() > longest {
            self.0.push((field, FieldCode::TooLong));
        }
        self.check(field, !text.contains(char::is_control));
        text.to_owned()
    }

    /// Something with a form of its own, such as an address or a language. After
    /// [`Self::finish`] has passed, the answer is never a refusal.
    pub fn read<T: FromStr>(&mut self, field: &'static str, typed: &str) -> Result<T, Refusal> {
        let code = if typed.trim().is_empty() {
            FieldCode::Missing
        } else {
            FieldCode::WrongForm
        };
        typed.trim().parse().map_err(|_| {
            self.0.push((field, code));
            Refusal::fields(&[(field, code)])
        })
    }

    /// A name that no other one in the same list has.
    pub fn new_name<'n>(
        &mut self,
        field: &'static str,
        typed: &str,
        mut others: impl Iterator<Item = &'n str>,
    ) -> String {
        let name = self.text(field, typed, LONGEST_NAME);
        if others.any(|other| other.eq_ignore_ascii_case(&name)) {
            self.0.push((field, FieldCode::Taken));
        }
        name
    }

    pub fn check(&mut self, field: &'static str, fits: bool) {
        if !fits {
            self.0.push((field, FieldCode::WrongForm));
        }
    }

    pub fn finish(self) -> Result<(), Refusal> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(Refusal::fields(&self.0))
        }
    }
}
