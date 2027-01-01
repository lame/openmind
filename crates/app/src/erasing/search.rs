//! What still names a client is looked for before anything is deleted, a part at a time, so that
//! others get their turn in between. Then all of it is deleted at once.

use std::rc::Rc;

use jiff::SignedDuration;
use openmind_core::id::{Id, Person};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::erasing::{NamedBy, Trace, TraceIn};
use openmind_ports::repos::imports::ImportRow;

use crate::action::Ask;
use crate::imports::erased::{StagedClient, StagedOf};
use crate::pieces::{at_once, room, walk};

/// Rows that are read in the time of one session with its bookings.
const ROWS: u32 = 2;
/// Words that are looked for in one go.
const WORDS: usize = 4;
/// What came this long before the search is looked at once more at its end. An answer has the time at
/// which its command was sent, and that one may have taken a while.
const CAME_BEFORE: SignedDuration = SignedDuration::from_mins(-10);

/// What is deleted besides what stands under their ids.
pub(super) struct Found {
    traces: Vec<Trace>,
    /// What imports that are still worked on hold of them under another number.
    staged: Rc<StagedOf>,
}

impl Found {
    pub fn forget(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
        repos.erasing().forget_traces(&self.traces)?;
        self.staged.forget(repos, &ask.secrets.root)
    }
}

/// What was found until now, and where the next part begins.
#[derive(Default)]
struct SoFar {
    place: usize,
    after: Vec<String>,
    traces: Vec<Trace>,
}

impl SoFar {
    fn step(&mut self, repos: &dyn Repos, named: &NamedBy, most: u32) -> Result<bool, DbFault> {
        let Some(place) = TraceIn::ALL.get(self.place).copied() else {
            return Ok(false);
        };
        let until = repos.erasing().next_part(place, &self.after, most)?;
        let between = (self.after.as_slice(), until.as_deref());
        self.traces
            .extend(repos.erasing().traces(place, between, named)?);
        if until.is_none() {
            self.place = self.place.saturating_add(1);
        }
        self.after = until.unwrap_or_default();
        Ok(true)
    }
}

/// Looks for all that names these people. `marks` are the hashes that will stand for them.
///
/// If their names, their addresses, their marks or an import changed meanwhile, it begins anew. What
/// came since is looked at in the round that deletes. What was there does not change: an answer and
/// the text of an effect are written once.
pub(super) fn search(
    people: &[Id<Person>],
    marks: &[String],
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Found, DbFault> {
    let named = repos.erasing().named_by(people)?;
    let imports: Vec<ImportRow> = repos.imports().all()?;
    let about = format!("{named:?} {imports:?}");
    let all = at_once(ask.pieces);
    let times = u32::try_from(named.words.len().div_ceil(WORDS)).unwrap_or(u32::MAX);
    let most = all
        .saturating_mul(ROWS)
        .checked_div(times)
        .unwrap_or(1)
        .max(1);
    let old = walk(
        ask.pieces,
        &format!("traces {about}"),
        |so_far: &mut SoFar| {
            room(ask.pieces, all)?;
            so_far.step(repos, &named, most)
        },
    )?;
    let staged = StagedClient {
        repos,
        root: &ask.secrets.root,
        marks,
    };
    let staged = staged.find(&imports, ask.pieces, &format!("staged {marks:?} {about}"))?;
    let mut traces = old.traces.clone();
    let since = after(ask.now, CAME_BEFORE);
    traces.extend(repos.erasing().new_traces(since, &named)?);
    Ok(Found { traces, staged })
}
