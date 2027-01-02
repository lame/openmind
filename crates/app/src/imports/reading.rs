//! Reads the files of a round, some rows at a time.

use std::collections::BTreeSet;

use jiff::Timestamp;
use openmind_core::id::{Id, StoredFile};
use openmind_core::import::columns::{Columns, Field, fields_of};
use openmind_core::import::csv::{Rest, Rows, rows};
use openmind_core::import::plan::{Fetched, Head, Layout, Step, value_left};
use openmind_core::import::record::Record;
use openmind_core::import::translate::{Reading, Translated, translate};
use openmind_core::import::{ImportPart, Trouble, TroubleKind, Verdict};
use openmind_core::keys::{Purpose, RootKey};
use openmind_ports::database::DbFault;
use openmind_ports::files::Files;
use openmind_ports::repos::imports::{Again, ImportFileRow, ImportRow, KeptRow, Outside, ReadRow};
use openmind_ports::repos::{Repos, Store};

use super::erased;
use super::files::parts;
use super::job::{PAST_AT_ONCE as SWEPT_AT_ONCE, Went, change, in_step};
use super::round::Round;
use crate::action::Ask;
use crate::sealed::Sealed;

/// More than the longest rows of a step, and no more than two parts of a file in memory.
const PIECE: u64 = 256 * 1024;
const ROWS_AT_ONCE: usize = 200;
/// They are only kept, so more fit in a step.
const PAST_AT_ONCE: usize = 400;
/// Rows that say the same, such as two passes bought on one day.
const MOST_ALIKE: u32 = 200;

/// A file that was read as far as it goes, and what is next.
struct Piece {
    file: ImportFileRow,
    head: Head,
    layout: Layout,
    rows: Rows,
    /// Where the next piece begins.
    next: u64,
}

impl Piece {
    fn is_last(&self) -> bool {
        self.next >= u64::from(self.file.bytes)
    }
}

/// `None`: nobody can read it. It says so, and a person takes the file away.
async fn piece(
    (file, at): (ImportFileRow, u64),
    files: &Sealed<'_>,
) -> Result<Option<Piece>, DbFault> {
    let (Some(head), Some(layout)) = (file.head.clone(), file.layout.clone()) else {
        return Ok(None);
    };
    let until = at.saturating_add(PIECE);
    let read = parts(&file)?.read(files, at..until).await;
    if files.broken.get() {
        return Ok(None);
    }
    let bytes = read.map_err(|_| DbFault::Unavailable)?;
    let rest = if until < u64::from(file.bytes) {
        Rest::Follows
    } else {
        Rest::None
    };
    let most = if layout.part.is_history() {
        PAST_AT_ONCE
    } else {
        ROWS_AT_ONCE
    };
    let Ok(rows) = rows(&bytes, head.separator, most, rest) else {
        return Ok(None);
    };
    let used = u64::try_from(rows.used).unwrap_or(u64::MAX);
    if used == 0 && !bytes.is_empty() {
        return Ok(None);
    }
    let next = if bytes.is_empty() {
        u64::from(file.bytes)
    } else {
        at.saturating_add(used)
    };
    Ok(Some(Piece {
        file,
        head,
        layout,
        rows,
        next,
    }))
}

/// Reads the next rows of a file.
pub(super) async fn read(
    (store, files): (&dyn Store, &dyn Files),
    import: &ImportRow,
    (file, at): (&Id<StoredFile>, u64),
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let row = change(store, |repos| repos.imports().file(file))?;
    let row = row.ok_or(DbFault::Corrupt {
        column: "step_json",
    })?;
    let piece = piece((row, at), &Sealed::new(files, ask, Purpose::ImportFile)).await?;
    in_step((store, import), ask, |repos| match &piece {
        Some(piece) => keep(piece, import, repos, ask),
        None => stop(import, repos),
    })
}

/// The files of this round count as not read, so all of them are read again with the next one.
pub(super) fn forget_round(import: &ImportRow, repos: &dyn Repos) -> Result<(), DbFault> {
    for file in repos.imports().files(&import.id)? {
        if file.read_in.is_none_or(|round| round == import.round) {
            let file = ImportFileRow {
                read_in: None,
                rows_read: 0,
                ..file
            };
            repos.imports().put_file(&file)?;
        }
    }
    Ok(())
}

fn stop(import: &ImportRow, repos: &dyn Repos) -> Result<Went, DbFault> {
    forget_round(import, repos)?;
    Ok(Went::from(ImportRow {
        step: None,
        fault: Some("unreadable_file".to_owned()),
        ..import.clone()
    }))
}

fn keep(
    piece: &Piece,
    import: &ImportRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Went, DbFault> {
    let round = Round::new(import, repos, ask)?;
    let reading = Reading {
        part: piece.layout.part,
        columns: &piece.layout.columns,
        writing: &piece.layout.writing,
        zone: &round.studio.time_zone,
        today: round.today,
    };
    let mut count = 0_u32;
    for cells in &piece.rows.rows {
        if let Some(mut row) = translate(cells, reading) {
            if erased::is_erased(reading.part, &row.record, &round)? {
                continue;
            }
            if reading.part == ImportPart::People && import.round > 1 {
                add_said_before(&mut row, (reading.part, &piece.layout.columns), &round)?;
            }
            keep_row(reading.part, row, &round)?;
            count = count.saturating_add(1);
        }
    }
    let rows_before = if piece.head.starts == piece.next {
        0
    } else {
        piece.file.rows_read
    };
    repos.imports().put_file(&ImportFileRow {
        rows_read: rows_before.saturating_add(count),
        read_in: piece.is_last().then_some(import.round),
        ..piece.file.clone()
    })?;
    let step = if piece.is_last() {
        after_file(import, repos)?
    } else {
        Step::Read {
            file: piece.file.id.clone(),
            at: piece.next,
        }
    };
    Ok(Went::from(ImportRow {
        step: Some(step),
        ..import.clone()
    }))
}

/// What has no column is not said. So what was said about it before still counts, and an empty cell
/// takes it away. One that we cannot read does not.
pub(super) fn add_said_before(
    said: &mut Translated,
    (part, columns): (ImportPart, &Columns),
    round: &Round<'_>,
) -> Result<(), DbFault> {
    let id = said.record.outside_id(part);
    let imports = round.repos.imports();
    let before = imports.find(&round.import.id, part, Outside::Id(&id))?;
    let Some(before) = before.into_iter().next() else {
        return Ok(());
    };
    for (field, _) in fields_of(part).iter().copied() {
        let unreadable = Trouble::of(TroubleKind::Unreadable, field);
        let is_said = columns.contains_key(&field) && !said.troubles.contains(&unreadable);
        if is_said || !is_kept(part, field) {
            continue;
        }
        if let Some(value) = before.record.text(field) {
            said.record.set(field, value.to_owned());
        }
    }
    if part == ImportPart::Passes && !columns.contains_key(&Field::ValueLeft) {
        value_now(&mut said.record, &before.record);
    }
    Ok(())
}

/// What someone who does not say it leaves as it was. Of the rest, other columns may say the same in
/// another way.
fn is_kept(part: ImportPart, field: Field) -> bool {
    match part {
        // The whole name makes the two others, or is not there because of them.
        ImportPart::People => !matches!(
            field,
            Field::GivenName | Field::FamilyName | Field::FullName
        ),
        ImportPart::Passes => matches!(field, Field::Price | Field::ValueLeft),
        ImportPart::Sessions => field == Field::Room,
        ImportPart::Bookings | ImportPart::Appointments => {
            matches!(field, Field::BookedAt | Field::CancelledAt)
        }
        ImportPart::Credit
        | ImportPart::GiftCards
        | ImportPart::Memberships
        | ImportPart::PastVisits
        | ImportPart::PastSales
        | ImportPart::SavedCards => false,
    }
}

/// What was left of the price goes down with the visits. After some came back, nobody said it.
fn value_now(record: &mut Record, before: &Record) {
    let left = |record: &Record| record.count(Field::VisitsLeft);
    if left(record) == left(before) {
        return;
    }
    let was = record
        .take(Field::ValueLeft)
        .and(before.cents(Field::ValueLeft));
    if let Some(value) = value_left(None, was, left(record), left(before)) {
        record.set(Field::ValueLeft, value.get().to_string());
    }
}

fn after_file(import: &ImportRow, repos: &dyn Repos) -> Result<Step, DbFault> {
    let mut files = repos.imports().files(&import.id)?.into_iter();
    let next = files.find(|file| file.read_in.is_none());
    Ok(next.map_or(Step::Sweep, |file| Step::Read {
        at: file.head.map_or(0, |head| head.starts),
        file: file.id,
    }))
}

/// Whether two rows that say the same are two things, such as two passes or two sales of one day,
/// and not one that the report has twice.
fn can_be_two(part: ImportPart, id: &str) -> bool {
    part == ImportPart::PastSales || (part == ImportPart::Passes && id.starts_with('~'))
}

/// Its name and what tells a change, which both stay after the rest is forgotten. The code of a gift
/// card is money and can be short, so nobody may find it out from them by trying.
fn marks(part: ImportPart, record: &Record, root: &RootKey) -> (String, String) {
    let (id, hash) = (record.outside_id(part), record.hash());
    if part != ImportPart::GiftCards {
        return (id, hash);
    }
    let mark = |text: &str| root.mark_text(Purpose::GiftCode, text);
    (format!("~{}", mark(&id)), mark(&hash))
}

/// A row as it is kept.
pub(super) fn read_row(part: ImportPart, row: Translated, root: &RootKey) -> ReadRow {
    let is_usable = row.is_usable();
    let Translated { record, troubles } = row;
    let (outside_id, hash) = marks(part, &record, root);
    ReadRow {
        part,
        outside_id,
        other_name: record.other_name(part),
        who: record.who(part).map(str::to_owned),
        hash,
        sort: record.sort(part),
        record,
        troubles,
        // Others find out more later, but this one is lost for what it says itself.
        verdict: if is_usable {
            Verdict::Unchecked
        } else {
            Verdict::Problem
        },
    }
}

fn keep_row(part: ImportPart, row: Translated, round: &Round<'_>) -> Result<(), DbFault> {
    let mut new = read_row(part, row, &round.ask.secrets.root);
    let imports = round.repos.imports();
    let import = round.import;
    let first = new.outside_id.clone();
    for number in 2..MOST_ALIKE {
        let KeptRow::Twice { same } = imports.keep(&import.id, &new, import.round)? else {
            return Ok(());
        };
        if !can_be_two(part, &first) {
            return if same {
                Ok(())
            } else {
                not_the_same(&new, round)
            };
        }
        new.outside_id = format!("{first}#{number}");
    }
    // So many of one kind are a mistake in the report. A person looks at it.
    new.outside_id = first;
    not_the_same(&new, round)
}

/// The row that came first says that there is another.
fn not_the_same(row: &ReadRow, round: &Round<'_>) -> Result<(), DbFault> {
    let imports = round.repos.imports();
    let id = Outside::Id(&row.outside_id);
    for mut first in imports.find(&round.import.id, row.part, id)? {
        let trouble = Trouble::of(TroubleKind::Repeated, Record::name_field(row.part));
        if !first.troubles.contains(&trouble) {
            first.troubles.push(trouble);
        }
        first.verdict = Verdict::Problem;
        imports.mark(&round.import.id, &first)?;
    }
    Ok(())
}

/// When the direct reading of this round began for this part, if it covers it.
fn direct_at(fetched: &[&Fetched], part: ImportPart) -> Option<Timestamp> {
    let found = fetched.iter().find(|one| one.covers.contains(&part))?;
    Some(found.began_at.unwrap_or(found.at))
}

/// What is not in the files any more is gone. People and what is past stay. Answers whether there
/// is more to do.
pub(super) fn sweep(round: &Round<'_>) -> Result<bool, DbFault> {
    let Some(quick) = round.soon() else {
        return sweep_all(round);
    };
    let classes = &quick.classes;
    let imports = round.repos.imports();
    imports.sweep_classes(&round.import.id, classes, round.import.round, SWEPT_AT_ONCE)
}

/// The sweep of a whole reading: files too, and what other files may change.
fn sweep_all(round: &Round<'_>) -> Result<bool, DbFault> {
    let mut is_more = false;
    let (import, imports) = (round.import, round.repos.imports());
    let files = imports.files(&import.id)?;
    let part_of = |file: &ImportFileRow| file.layout.as_ref().map(|layout| layout.part);
    let is_new = |file: &&ImportFileRow| file.read_in == Some(import.round);
    let mut new: BTreeSet<ImportPart> = files.iter().filter(is_new).filter_map(part_of).collect();
    let fetched: Vec<&Fetched> = import
        .fetched
        .iter()
        .filter(|fetched| fetched.round == import.round)
        .collect();
    new.extend(
        fetched
            .iter()
            .flat_map(|fetched| fetched.covers.iter().copied()),
    );
    for part in new.into_iter().filter(|part| !part.is_history()) {
        if part != ImportPart::People {
            is_more |= imports.sweep(&import.id, part, import.round, SWEPT_AT_ONCE)?;
        }
        let came = files.iter().filter(is_new);
        let came = came.filter(|file| part_of(file) == Some(part));
        let at = came
            .map(|file| file.added_at)
            .max()
            .or_else(|| direct_at(&fetched, part));
        if let Some(at) = at {
            let read = (import.round, at);
            round
                .repos
                .practice()
                .note_reading(&import.id, part, read)?;
        }
        // Nobody needs the files that these replaced.
        let was_read = |file: &&ImportFileRow| file.read_in.is_some() && !is_new(file);
        let is_old = |file: &&ImportFileRow| part_of(file) == Some(part) && was_read(file);
        for file in files.iter().filter(is_old) {
            super::files::remove(file, round.repos, round.ask)?;
        }
    }
    // What could not come over before may do so now, because of another file.
    for part in ImportPart::ALL {
        // A client or a visit of long ago stays what it is, and there may be millions.
        let is_settled = part == ImportPart::People || part.is_history();
        let how = if is_settled { Again::Open } else { Again::All };
        is_more |= imports.uncheck(&import.id, part, how, SWEPT_AT_ONCE)?;
    }
    Ok(is_more)
}
