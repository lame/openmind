//! Reads what takes long in pieces, so that others get their turn in between.
//!
//! Nobody else is served while the database is read. So the action runs in rounds: each reads a few
//! pieces more, keeps them here, and stops. The one that finds all its pieces here answers. What
//! changes between two rounds may be in one piece and not in another, as if the report had been asked
//! for a moment earlier or later.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use openmind_ports::apart::{AsksCopy, Question, Said};
use openmind_ports::database::DbFault;

/// How much one round reads, in sessions with their bookings. They take about 8 ms, and two to three
/// times as long on the platform.
pub const AT_ONCE: u32 = 800;
/// What it costs to count what there is on each day of a month, before the days are cut.
pub const LOOK: u32 = 100;
/// What a statement costs that finds nothing.
const ONE: u32 = 10;

/// What the copy for reports was asked for one answer.
#[derive(Debug, Default)]
struct Beside {
    /// Without one, everything is read here.
    is_there: bool,
    next: Option<Question>,
    /// `None`: it could not be asked, so that is read here.
    said: BTreeMap<Question, Option<Said>>,
}

/// What was read for one answer.
#[derive(Debug)]
pub struct Pieces {
    at_once: u32,
    kept: RefCell<BTreeMap<String, Rc<dyn Any>>>,
    read: Cell<u32>,
    waits: Cell<bool>,
    copy: RefCell<Beside>,
}

impl Default for Pieces {
    fn default() -> Self {
        Self::of(AT_ONCE)
    }
}

impl Pieces {
    /// A round ends once it has read this much. It always reads one piece.
    pub fn of(at_once: u32) -> Self {
        Self {
            at_once,
            kept: RefCell::default(),
            read: Cell::new(0),
            waits: Cell::new(false),
            copy: RefCell::default(),
        }
    }

    /// The same where a copy for reports can be asked.
    pub fn beside_a_copy(at_once: u32) -> Self {
        let pieces = Self::of(at_once);
        pieces.copy.borrow_mut().is_there = true;
        pieces
    }

    /// Asks the copy what the last round wanted to know of it. Whether it wanted that.
    pub async fn ask_copy(&self, copy: Option<&dyn AsksCopy>) -> bool {
        let next = self.copy.borrow_mut().next.take();
        let Some(question) = next else {
            return false;
        };
        let said = match copy {
            Some(copy) => copy.ask(&question).await,
            None => None,
        };
        self.copy.borrow_mut().said.insert(question, said);
        true
    }

    /// What the copy said to this. `None`: read it here. A question it has not heard yet ends the
    /// round.
    fn said(&self, question: &Question) -> Result<Option<Said>, DbFault> {
        let mut copy = self.copy.borrow_mut();
        if !copy.is_there {
            return Ok(None);
        }
        if let Some(said) = copy.said.get(question) {
            return Ok(said.clone());
        }
        copy.next = Some(question.clone());
        self.waits.set(true);
        Err(DbFault::Unavailable)
    }

    /// Whether the last round left something to read. Then its answer is none, and the same is to be
    /// asked again.
    pub fn go_on(&self) -> bool {
        self.read.set(0);
        self.waits.replace(false)
    }

    fn has_room(&self, size: u32) -> bool {
        let read = self.read.get();
        read == 0 || read.saturating_add(size) <= self.at_once
    }

    fn read<T: 'static>(
        &self,
        name: String,
        size: u32,
        work: impl FnOnce() -> Result<T, DbFault>,
    ) -> Result<Rc<T>, DbFault> {
        let kept = self.kept.borrow().get(&name).cloned();
        if let Some(kept) = kept {
            return kept
                .downcast()
                .map_err(|_| DbFault::Corrupt { column: "piece" });
        }
        self.room(size)?;
        let piece = Rc::new(work()?);
        self.keep(name, piece.clone());
        Ok(piece)
    }

    fn room(&self, size: u32) -> Result<(), DbFault> {
        let size = size.saturating_add(ONE);
        if !self.has_room(size) {
            self.waits.set(true);
            return Err(DbFault::Unavailable);
        }
        self.read.set(self.read.get().saturating_add(size));
        Ok(())
    }

    fn keep(&self, name: String, what: Rc<dyn Any>) {
        self.kept.borrow_mut().insert(name, what);
    }

    /// What an earlier round left: the end of the walk, or where it stopped.
    fn walked<S: 'static>(&self, name: &str) -> Result<Walked<S>, DbFault> {
        let kept = self.kept.borrow_mut().remove(name);
        let Some(kept) = kept else {
            return Ok(Walked::Nothing);
        };
        let kept = match kept.downcast::<S>() {
            Ok(whole) => return Ok(Walked::All(whole)),
            Err(kept) => kept.downcast::<SoFar<S>>().ok(),
        };
        let so_far = kept.and_then(Rc::into_inner);
        let SoFar(so_far) = so_far.ok_or(DbFault::Corrupt { column: "piece" })?;
        Ok(Walked::Some(so_far))
    }
}

/// A walk that is not at its end.
struct SoFar<S>(S);

enum Walked<S> {
    Nothing,
    Some(S),
    All(Rc<S>),
}

/// How large a piece may be.
pub fn at_once(pieces: Option<&Pieces>) -> u32 {
    pieces.map_or(AT_ONCE, |pieces| pieces.at_once)
}

/// What the copy said to this question. `None`: it is to be read here.
pub fn from_copy(pieces: Option<&Pieces>, question: &Question) -> Result<Option<Said>, DbFault> {
    pieces.map_or(Ok(None), |pieces| pieces.said(question))
}

/// One piece. Its name stands for what it asks, and `size` for how long it takes. Without `pieces`
/// everything is read in one go.
pub fn piece<T: 'static>(
    pieces: Option<&Pieces>,
    name: String,
    size: u32,
    work: impl FnOnce() -> Result<T, DbFault>,
) -> Result<Rc<T>, DbFault> {
    match pieces {
        Some(pieces) => pieces.read(name, size, work),
        None => work().map(Rc::new),
    }
}

/// Asks for the time to read this much, before it is read. Without `pieces` there is always enough.
pub fn room(pieces: Option<&Pieces>, size: u32) -> Result<(), DbFault> {
    pieces.map_or(Ok(()), |pieces| pieces.room(size))
}

/// Walks through many parts and keeps only what they came to, not each of them. Otherwise every round
/// would add up again what all rounds before it had read. `step` takes the next part, and answers
/// `false` when there is none. It asks for [`room`] first, and changes nothing if it gets none.
pub fn walk<S: Default + 'static, E: From<DbFault>>(
    pieces: Option<&Pieces>,
    name: &str,
    mut step: impl FnMut(&mut S) -> Result<bool, E>,
) -> Result<Rc<S>, E> {
    let walked = pieces.map_or(Ok(Walked::Nothing), |pieces| pieces.walked(name))?;
    let keep = |what: Rc<dyn Any>| {
        if let Some(pieces) = pieces {
            pieces.keep(name.to_owned(), what);
        }
    };
    let mut so_far = match walked {
        Walked::Nothing => S::default(),
        Walked::Some(so_far) => so_far,
        Walked::All(whole) => {
            keep(whole.clone());
            return Ok(whole);
        }
    };
    loop {
        match step(&mut so_far) {
            Ok(true) => {}
            Ok(false) => break,
            Err(fault) => {
                keep(Rc::new(SoFar(so_far)));
                return Err(fault);
            }
        }
    }
    let whole = Rc::new(so_far);
    keep(whole.clone());
    Ok(whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pieces: &Pieces, name: &str, size: u32) -> Option<u32> {
        let read = piece(Some(pieces), name.to_owned(), size, || Ok(size));
        read.ok().map(|found| *found)
    }

    #[test]
    fn a_round_reads_what_fits_and_the_next_goes_on() {
        let pieces = Pieces::of(100);
        assert_eq!(read(&pieces, "one", 50), Some(50));
        assert_eq!(
            read(&pieces, "two", 50),
            None,
            "no room with what each costs"
        );
        assert!(pieces.go_on());
        assert_eq!(read(&pieces, "one", 50), Some(50), "kept");
        assert_eq!(read(&pieces, "two", 50), Some(50));
        assert!(!pieces.go_on(), "nothing is left");
    }

    #[test]
    fn what_is_too_large_is_read_alone_and_not_never() {
        let pieces = Pieces::of(100);
        assert_eq!(read(&pieces, "large", 5_000), Some(5_000));
        assert_eq!(read(&pieces, "small", 1), None);
        assert!(pieces.go_on());
        assert_eq!(read(&pieces, "small", 1), Some(1));
    }

    #[test]
    fn a_fault_is_no_reason_to_ask_again() {
        let pieces = Pieces::of(100);
        let failed: Result<Rc<u32>, _> = piece(Some(&pieces), "one".to_owned(), 1, || {
            Err(DbFault::TooLarge)
        });
        assert!(matches!(failed, Err(DbFault::TooLarge)));
        assert!(!pieces.go_on());
        let other: Result<Rc<u64>, _> = {
            assert_eq!(read(&pieces, "one", 1), Some(1));
            piece(Some(&pieces), "one".to_owned(), 1, || Ok(1))
        };
        assert!(other.is_err(), "of another type");
    }

    #[test]
    fn a_walk_goes_on_where_it_stopped_and_takes_each_part_once() {
        let pieces = Pieces::of(25);
        let taken = Cell::new(0_u32);
        let take = |sum: &mut Vec<usize>| {
            let has_more = sum.len() < 5;
            if has_more {
                room(Some(&pieces), 0)?;
                taken.set(taken.get().saturating_add(1));
                sum.push(sum.len());
            }
            Ok::<_, DbFault>(has_more)
        };
        let go = || walk(Some(&pieces), "all", take);
        assert!(go().is_err());
        assert!(pieces.go_on());
        assert!(go().is_err());
        assert!(pieces.go_on());
        assert_eq!(*go().unwrap(), [0, 1, 2, 3, 4]);
        assert!(!pieces.go_on());
        assert_eq!(go().unwrap().len(), 5, "kept");
        assert_eq!(taken.get(), 5);
    }
}
