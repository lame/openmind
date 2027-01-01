//! The way back: follows the files of one generation from a full copy on, and hands out its changes
//! until the moment that is wanted.

use super::{Opened, Place, Said};

/// How far to go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Until {
    /// The last whole change that ended by then, in milliseconds.
    Moment(i64),
    /// Exactly this line.
    Line(Place),
}

/// Why it cannot go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Torn {
    /// The files do not belong together, or not to this full copy.
    Broken,
    /// The full copy is newer than the moment.
    CopyIsLater,
}

/// The end of the last change that counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reached {
    pub at_ms: i64,
    pub end: Place,
}

#[derive(Debug)]
pub struct Chain {
    /// The line that the full copy goes up to.
    from: Place,
    until: Until,
    /// The file before, and what the next one has to call it.
    last: Option<(u64, String)>,
    /// Whether the lines are newer than the full copy.
    is_past_copy: bool,
    /// Of a change whose end did not come yet.
    open: Vec<Said>,
    reached: Option<Reached>,
    is_over: bool,
}

impl Chain {
    pub fn new(from: Place, until: Until) -> Self {
        Self {
            from,
            until,
            last: None,
            is_past_copy: false,
            open: Vec::new(),
            reached: None,
            is_over: false,
        }
    }

    /// Whether this can be the next file. More than one may have been written under its name.
    pub fn fits(&self, file: &Opened) -> bool {
        self.last.as_ref().is_none_or(|(place, sha256)| {
            Some(file.head.place) == place.checked_add(1)
                && file.head.before.as_ref() == Some(sha256)
        })
    }

    /// The moment was reached, so no more files are needed.
    pub fn is_over(&self) -> bool {
        self.is_over
    }

    /// Whether it came to the very moment that is wanted. So a fault after it does no harm, and who
    /// is told until when the files are good can ask for that.
    pub fn is_there(&self) -> bool {
        let at = self.reached.as_ref().map(|reached| reached.at_ms);
        matches!(self.until, Until::Moment(moment) if at == Some(moment))
    }

    /// Where it ended. `None` if nothing after the full copy counts.
    pub fn reached(&self) -> Option<&Reached> {
        self.reached.as_ref()
    }

    /// Whether the lines went on from the full copy, and came to where they should.
    pub fn is_whole(&self) -> bool {
        self.is_past_copy && (self.is_over || matches!(self.until, Until::Moment(_)))
    }

    /// Takes the next file. Answers the lines that count now, without the ends.
    pub fn take(&mut self, file: Opened) -> Result<Vec<Said>, Torn> {
        if !self.fits(&file) {
            return Err(Torn::Broken);
        }
        let is_first = file.head.place == 0;
        self.last = Some((file.head.place, file.sha256));
        let mut counts = Vec::new();
        for (number, said) in file.lines {
            if self.is_over {
                break;
            }
            let (Some(number), Said::End(mark)) = (number, &said) else {
                self.open.push(said);
                continue;
            };
            let change = std::mem::take(&mut self.open);
            let end = Place {
                number,
                mark: mark.mark.clone(),
            };
            if self.ends(end, mark.at_ms, is_first)? {
                counts.extend(change);
            }
        }
        Ok(counts)
    }

    /// A change ends here. Whether it counts.
    fn ends(&mut self, end: Place, at_ms: i64, is_first: bool) -> Result<bool, Torn> {
        if !self.is_past_copy && !self.is_after_copy(&end, at_ms, is_first)? {
            return Ok(false);
        }
        if matches!(self.until, Until::Moment(moment) if at_ms > moment) {
            self.is_over = true;
            return Ok(false);
        }
        self.is_over = self.ends_at(&end)?;
        self.reached = Some(Reached { at_ms, end });
        Ok(true)
    }

    /// Looks for the line that the full copy goes up to. What ends there is in the copy. Whether this
    /// one comes after it.
    fn is_after_copy(&mut self, end: &Place, at_ms: i64, is_first: bool) -> Result<bool, Torn> {
        if end.number < self.from.number {
            return Ok(false);
        }
        if end.number > self.from.number {
            // Before the first file nothing changed since the copy, so its line is in none.
            self.is_past_copy = is_first;
            return is_first.then_some(true).ok_or(Torn::Broken);
        }
        if end.mark != self.from.mark {
            return Err(Torn::Broken);
        }
        if matches!(self.until, Until::Moment(moment) if at_ms > moment) {
            return Err(Torn::CopyIsLater);
        }
        self.is_past_copy = true;
        self.is_over = self.ends_at(end)?;
        self.reached = Some(Reached {
            at_ms,
            end: end.clone(),
        });
        Ok(false)
    }

    fn ends_at(&self, end: &Place) -> Result<bool, Torn> {
        let Until::Line(wanted) = &self.until else {
            return Ok(false);
        };
        if end.number > wanted.number || (end.number == wanted.number && end != wanted) {
            return Err(Torn::Broken);
        }
        Ok(end == wanted)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Head, Mark};
    use super::*;
    use crate::backup::Change;
    use crate::id::Id;
    use jiff::Timestamp;

    fn place(number: i64) -> Place {
        Place {
            number,
            mark: format!("m{number}"),
        }
    }

    fn row(name: &str) -> (Option<i64>, Said) {
        let change = Change::Gone {
            key: name.to_owned(),
        };
        let table = "people".to_owned();
        (None, Said::Row { table, change })
    }

    /// Ended at ten times its number.
    fn end(number: i64) -> (Option<i64>, Said) {
        let mark = Mark {
            at_ms: number.saturating_mul(10),
            mark: place(number).mark,
            is_by_hand: false,
        };
        (Some(number), Said::End(mark))
    }

    fn file(place: u64, lines: Vec<(Option<i64>, Said)>) -> Opened {
        let before = place.checked_sub(1).map(|before| format!("s{before}"));
        Opened {
            head: Head::new((Id::example(1), place), before, Timestamp::UNIX_EPOCH),
            lines,
            sha256: format!("s{place}"),
        }
    }

    fn files() -> Vec<Opened> {
        vec![
            file(0, vec![row("a"), end(2), row("b"), end(4)]),
            file(1, vec![]),
            file(2, vec![row("c"), row("d")]),
            file(3, vec![row("e"), end(8), row("f"), end(10)]),
        ]
    }

    fn key_of(said: Said) -> String {
        match said {
            Said::Row {
                change: Change::Gone { key },
                ..
            } => key,
            Said::Row { .. } | Said::Step { .. } | Said::Begin | Said::End(_) => String::new(),
        }
    }

    fn goes(from: i64, until: Until, files: Vec<Opened>) -> Result<(Vec<String>, Chain), Torn> {
        let mut chain = Chain::new(place(from), until);
        let mut keys = Vec::new();
        for file in files {
            keys.extend(chain.take(file)?.into_iter().map(key_of));
        }
        Ok((keys, chain))
    }

    #[test]
    fn only_whole_changes_after_the_copy_and_by_then_count() {
        for (from, until, wanted, ended) in [
            (2, Until::Moment(i64::MAX), "b c d e f", 10),
            (2, Until::Moment(80), "b c d e", 8),
            (2, Until::Moment(79), "b", 4),
            (4, Until::Moment(40), "", 4),
            (2, Until::Line(place(8)), "b c d e", 8),
            (8, Until::Line(place(8)), "", 8),
            // Nothing changed between the copy and the first file.
            (1, Until::Moment(20), "a", 2),
        ] {
            let (keys, chain) = goes(from, until.clone(), files()).unwrap();
            let end = chain.reached().map(|reached| reached.end.number);
            assert_eq!(
                (keys.join(" ").as_str(), end),
                (wanted, Some(ended)),
                "{until:?}"
            );
            assert!(chain.is_whole());
        }
    }

    #[test]
    fn what_does_not_belong_together_stops_it() {
        let all = Until::Moment(i64::MAX);
        let skipped = files().into_iter().filter(|file| file.head.place != 1);
        assert!(matches!(
            goes(2, all.clone(), skipped.collect()),
            Err(Torn::Broken)
        ));
        let late = files().into_iter().skip(2).collect();
        assert!(matches!(goes(2, all.clone(), late), Err(Torn::Broken)));
        let mut other = Place {
            mark: "x".to_owned(),
            ..place(4)
        };
        let mut chain = Chain::new(other.clone(), all);
        assert_eq!(chain.take(files().remove(0)), Err(Torn::Broken));
        other.number = 8;
        assert!(matches!(
            goes(2, Until::Line(other), files()),
            Err(Torn::Broken)
        ));
        assert!(matches!(
            goes(4, Until::Moment(39), files()),
            Err(Torn::CopyIsLater)
        ));
    }

    #[test]
    fn it_is_whole_only_if_it_found_the_copy_and_came_to_the_line() {
        let (_, chain) = goes(50, Until::Moment(i64::MAX), vec![]).unwrap();
        assert!(!chain.is_whole());
        let first = files().into_iter().take(1).collect();
        let (_, chain) = goes(2, Until::Line(place(8)), first).unwrap();
        assert!(!chain.is_whole() && !chain.is_over());
    }
}
