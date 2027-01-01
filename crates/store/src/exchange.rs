//! What was gathered takes the place of what is there now (`docs/design/09-hosting.md`).
//!
//! The large tables are built beside the live ones first, whole and a little at a time, while the
//! studio works. So in the one transaction where everyone waits only names change hands, and the
//! small tables are filled. What comes after that in the same transaction, such as what stays of today
//! and newer steps, still takes longer the more there is.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use openmind_ports::backups::{Breath, Building, Shape};
use openmind_ports::database::{Database, DbFault, Dropped, Laid, Made, MadeKind, Sql, Table};

use crate::backup::{check_later, tables};
use crate::ledger;
use crate::migrations::{self, MigrateFault, Migration};

/// A table with more rows than this is built beside the live one.
const LARGE: u32 = 2_000;
/// Rows that are built at once.
const AT_ONCE: u32 = 5_000;

/// What the database of this moment is made of, without the migrations' own two tables.
pub fn shape(tx: &impl Sql) -> Result<Shape, DbFault> {
    let tables: Vec<_> = tables(tx)?.iter().map(Table::numbered).collect();
    let mut made = tx.made()?;
    made.retain(|made| !migrations::is_own(&made.table));
    Ok(Shape { tables, made })
}

/// The tables that each table points to.
type Parents = BTreeMap<String, Vec<String>>;

fn parents<'a>(made: impl IntoIterator<Item = &'a Made>) -> Parents {
    let tables = made.into_iter().filter(|made| made.kind == MadeKind::Table);
    let owned = |names: Vec<&str>| names.into_iter().map(str::to_owned).collect();
    tables
        .map(|made| (made.name.clone(), owned(made.parents())))
        .collect()
}

/// With those that they point to, and those that these point to. Rows cannot be there before what
/// they point to.
fn with_parents(names: BTreeSet<String>, parents: &Parents) -> BTreeSet<String> {
    let mut all = BTreeSet::new();
    let mut left: Vec<String> = names.into_iter().collect();
    while let Some(name) = left.pop() {
        if all.insert(name.clone()) {
            left.extend(parents.get(&name).into_iter().flatten().cloned());
        }
    }
    all
}

fn is_large(tx: &impl Sql, table: &Table) -> Result<bool, DbFault> {
    Ok(tx.place(table, None, LARGE)?.is_some())
}

fn large_live(tx: &impl Sql) -> Result<BTreeSet<String>, DbFault> {
    let mut large = BTreeSet::new();
    for table in tables(tx)? {
        if is_large(tx, &table)? {
            large.insert(table.name().to_owned());
        }
    }
    Ok(large)
}

/// One step of building. None of them keeps others waiting for long.
#[derive(Clone, Debug)]
enum Task {
    /// Tables that point to each other come together.
    Create(Vec<Made>),
    Fill {
        table: Table,
        after: Option<String>,
        /// Only if its rows point to others of it: what makes it anew.
        anew: Option<Made>,
    },
    /// These rows may point to later ones, so all of them come at once.
    FillWhole(Vec<Table>),
    Index(Made),
    /// What was gathered for it is not needed any more.
    Clear(Table),
}

#[derive(Debug)]
struct Builder<'a, D> {
    database: &'a D,
    /// The last one is next.
    tasks: Vec<Task>,
}

/// Plans to build what is large in the backup or today. What an earlier restore left must be gone.
pub(crate) fn begin<'a, D: Database>(
    database: &'a D,
    shape: &Shape,
) -> Result<Box<dyn Building + 'a>, DbFault> {
    database.look(|tx| {
        check_gathered(tx, shape)?;
        let mut large = large_live(tx)?;
        for table in &shape.tables {
            if is_large(tx, &table.staged())? {
                large.insert(table.name().to_owned());
            }
        }
        let then = parents(&shape.made);
        let live = parents(&tx.made()?);
        // Each side may point to more than the other.
        let apart = with_parents(with_parents(large, &live), &then);
        let mut tasks = tasks(shape, &apart, &then);
        tasks.reverse();
        let builder: Box<dyn Building> = Box::new(Builder { database, tasks });
        Ok(builder)
    })
}

fn tasks(shape: &Shape, apart: &BTreeSet<String>, parents: &Parents) -> Vec<Task> {
    let tables = shape.tables.iter();
    let tables: Vec<_> = tables.filter(|one| apart.contains(one.name())).collect();
    let place = |name: &String| tables.iter().position(|table| table.name() == name);
    let mut tasks = Vec::new();
    let mut left = &tables[..];
    while let Some((first, _)) = left.split_first() {
        let begins = tables.len().saturating_sub(left.len());
        let last = reach(begins, |at| {
            let name = tables.get(at).map_or(first.name(), |table| table.name());
            let own = parents.get(name).into_iter().flatten();
            own.filter_map(place).max()
        });
        let many = last.saturating_sub(begins).saturating_add(1);
        let (group, rest) = left.split_at(many);
        left = rest;
        add_group(&mut tasks, group, shape);
    }
    tasks
}

/// How far a group goes that begins here: to the last one that any of it points to.
fn reach(begins: usize, farthest: impl Fn(usize) -> Option<usize>) -> usize {
    let (mut at, mut last) = (begins, begins);
    while at <= last {
        last = farthest(at).unwrap_or(last).max(last);
        at = at.saturating_add(1);
    }
    last
}

fn add_group(tasks: &mut Vec<Task>, group: &[&Table], shape: &Shape) {
    let is_of = |made: &&Made| group.iter().any(|table| table.name() == made.table);
    let made = || shape.made.iter().filter(is_of);
    let of = |kind: MadeKind| made().filter(move |made| made.kind == kind).cloned();
    tasks.push(Task::Create(of(MadeKind::Table).collect()));
    match group {
        [table] => tasks.push(Task::Fill {
            table: (*table).clone(),
            after: None,
            anew: of(MadeKind::Table).next().filter(points_to_itself),
        }),
        group => tasks.push(Task::FillWhole(group.iter().copied().cloned().collect())),
    }
    tasks.extend(of(MadeKind::Index).map(Task::Index));
    tasks.extend(group.iter().map(|table| Task::Clear((*table).clone())));
}

fn points_to_itself(made: &Made) -> bool {
    made.parents().contains(&made.name.as_str())
}

impl<D: Database> Building for Builder<'_, D> {
    fn go_on(&mut self) -> Result<bool, DbFault> {
        let Some(task) = self.tasks.pop() else {
            return Ok(false);
        };
        let anew = match &task {
            Task::Fill { table, anew, .. } => anew.clone().map(|made| (table.clone(), made)),
            Task::Create(_) | Task::FillWhole(_) | Task::Index(_) | Task::Clear(_) => None,
        };
        match (self.database.transact(|tx| work(tx, task)), anew) {
            // A row points to one that comes later.
            (Err(DbFault::Constraint(_)), Some((table, made))) => {
                self.database
                    .transact(|tx| tx.drop_one(Dropped::Table(&table.beside())))?;
                self.tasks.push(Task::FillWhole(vec![table]));
                self.tasks.push(Task::Create(vec![made]));
            }
            (went, _) => self.tasks.extend(went?),
        }
        Ok(true)
    }
}

/// Does it. Answers what is left of it.
fn work(tx: &impl Sql, task: Task) -> Result<Option<Task>, DbFault> {
    match task {
        Task::Create(made) => {
            for made in &made {
                tx.lay(Laid::Beside(made))?;
            }
        }
        Task::Fill { table, after, anew } => {
            let until = tx.place(&table.staged(), after.as_deref(), AT_ONCE)?;
            tx.build(&table, after.as_deref(), until.as_deref())?;
            if until.is_some() {
                let after = until;
                return Ok(Some(Task::Fill { table, after, anew }));
            }
        }
        Task::FillWhole(tables) => {
            check_later(tx)?;
            for table in &tables {
                tx.build(table, None, None)?;
            }
        }
        Task::Index(made) => tx.lay(Laid::Beside(&made))?,
        Task::Clear(table) => tx.drop_one(Dropped::Table(&table.staged()))?,
    }
    Ok(None)
}

/// The names of the tables that were built.
fn built(tx: &impl Sql) -> Result<BTreeSet<String>, DbFault> {
    let aside = tx.aside_of_live()?.into_iter();
    let built = aside.filter(|made| made.kind == MadeKind::Table && made.is_next());
    Ok(built.map(|made| made.true_name().to_owned()).collect())
}

/// Otherwise it lacks a table of its release, or has one that its release did not know.
fn check_gathered(tx: &impl Sql, shape: &Shape) -> Result<BTreeSet<String>, DbFault> {
    let built = built(tx)?;
    let wanted = shape.tables.iter();
    let wanted = wanted.filter(|table| !built.contains(table.name()));
    let wanted: BTreeSet<_> = wanted
        .map(|table| table.staged().name().to_owned())
        .collect();
    let staged: BTreeSet<_> = tx.staged()?.into_iter().collect();
    if staged == wanted {
        Ok(built)
    } else {
        Err(DbFault::Corrupt { column: "table" })
    }
}

/// Everything live goes, and the backup takes its place, in the shape of this release. It is a part
/// of the transaction around it, in which [`check_later`] was said.
pub(crate) fn exchange(
    database: &impl Database,
    tx: &impl Sql,
    (version, shape): (u32, &Shape),
    (steps, now): (&[Migration], Timestamp),
) -> Result<(), MigrateFault> {
    let then = migrations::until(version)?;
    let built = check_gathered(tx, shape)?;
    make_room(tx, &built)?;
    for table in shape.tables.iter().filter(|one| built.contains(one.name())) {
        tx.lay(Laid::In(table))?;
    }
    let is_small = |made: &&Made| !built.contains(&made.table);
    let small = |kind: MadeKind| {
        let made = shape.made.iter().filter(is_small);
        made.filter(move |made| made.kind == kind)
    };
    for made in small(MadeKind::Table) {
        tx.lay(Laid::Truly(made))?;
    }
    for table in shape
        .tables
        .iter()
        .filter(|one| !built.contains(one.name()))
    {
        tx.settle(table)?;
    }
    for made in small(MadeKind::Index) {
        free_index(tx, &made.name)?;
        tx.lay(Laid::Truly(made))?;
    }
    let others = [MadeKind::View, MadeKind::Trigger];
    for made in shape.made.iter().filter(|made| others.contains(&made.kind)) {
        tx.lay(Laid::Truly(made))?;
    }
    migrations::stand_at(tx, then, now)?;
    name_for_steps(tx, steps.get(then.len()..).unwrap_or_default())?;
    migrations::migrate(database, steps, now)?;
    Ok(())
}

/// What was gathered takes its place in an empty database, by the same way as in a live one. Answers
/// what shape it had when it was made.
pub async fn settle(
    database: &impl Database,
    (version, steps): (u32, &[Migration]),
    (now, breath): (&dyn Fn() -> Timestamp, &dyn Breath),
) -> Result<Shape, MigrateFault> {
    let then = migrations::until(version)?;
    // Only to see it. The tables get their names in the exchange.
    let shape = database.look(|tx| {
        migrations::migrate(database, then, now())?;
        Ok::<_, MigrateFault>(shape(tx)?)
    })?;
    {
        let mut building = begin(database, &shape)?;
        while building.go_on()? {
            breath.take().await;
        }
    }
    database.transact(|tx| {
        ledger::begin_anew(tx)?;
        check_later(tx)?;
        exchange(database, tx, (version, &shape), (steps, now()))
    })?;
    Ok(shape)
}

/// Large tables get another name, with those they point to. The others go.
fn make_room(tx: &impl Sql, built: &BTreeSet<String>) -> Result<(), DbFault> {
    ledger::stop_recording(tx)?;
    let made = tx.made()?;
    // A table cannot get another name while a view or a trigger speaks of one that is missing.
    for kind in [MadeKind::View, MadeKind::Trigger] {
        for made in made.iter().filter(|made| made.kind == kind) {
            tx.drop_one(Dropped::Made(made))?;
        }
    }
    let mut large = large_live(tx)?;
    large.extend(built.iter().cloned());
    let parents = parents(&made);
    let mut away = with_parents(large, &parents);
    // In a damaged database a table may point to one that is missing. Put away, it would point to the
    // one that comes back under that name.
    let mut lost = parents.clone();
    while let Some(name) = lacks_parent(&lost) {
        lost.remove(&name);
        away.remove(&name);
    }
    // Rows go before what they point to.
    for table in tables(tx)?.iter().rev() {
        if away.contains(table.name()) {
            tx.lay(Laid::Away(table))?;
        } else {
            tx.drop_one(Dropped::Table(table))?;
        }
    }
    for table in tx.tables()? {
        tx.drop_one(Dropped::Table(&table))?;
    }
    Ok(())
}

fn lacks_parent(tables: &Parents) -> Option<String> {
    let is_missing = |parent: &String| !tables.contains_key(parent);
    let lacking = tables.iter().find(|(_, own)| own.iter().any(is_missing));
    lacking.map(|(name, _)| name.clone())
}

/// The tables that were put away keep the names of their indexes.
fn free_index(tx: &impl Sql, name: &str) -> Result<(), DbFault> {
    let aside = tx.aside_of_live()?;
    let index = aside
        .iter()
        .find(|made| made.kind == MadeKind::Index && made.name == name);
    index.map_or(Ok(()), |index| tx.drop_one(Dropped::Made(index)))
}

/// A newer step may make an index, or take one away by its name.
fn name_for_steps(tx: &impl Sql, steps: &[Migration]) -> Result<(), DbFault> {
    let words = |step: &Migration| {
        let is_part = |letter: char| letter.is_alphanumeric() || letter == '_';
        let words = step.sql.split(move |letter| !is_part(letter));
        words.map(str::to_owned).collect::<Vec<_>>()
    };
    let words: BTreeSet<_> = steps.iter().flat_map(words).collect();
    for made in tx.aside_of_live()? {
        if made.kind != MadeKind::Index || !words.contains(made.true_name()) {
            continue;
        }
        if made.is_next() {
            free_index(tx, made.true_name())?;
            tx.lay(Laid::Truly(&made))?;
        }
        if tx.aside_of_live()?.contains(&made) {
            tx.drop_one(Dropped::Made(&made))?;
        }
    }
    Ok(())
}

/// Indexes that a statement asks for by name. It fails while they have another one, so they get theirs
/// before all others.
const ASKED_FOR: [&str; 14] = [
    "contact_value",
    "effects_lane",
    "people_name",
    "one_old_system",
    "old_answers_differs",
    "old_notices_booking",
    "old_notices_class",
    "old_notices_heard",
    "old_notices_unknown",
    "import_rows_other",
    "import_rows_round",
    "import_rows_troubled",
    "import_rows_verdict",
    "import_rows_who",
];

/// Does one of the things that are left after a restore, or after one that was stopped: what was built
/// gets its true names, and tables that were put away go. Answers whether there was one.
pub fn clear_one(database: &impl Database) -> Result<bool, DbFault> {
    database.transact(clear_next)
}

pub(crate) fn clear_next(tx: &impl Sql) -> Result<bool, DbFault> {
    let aside = tx.aside_of_live()?;
    let (tables, indexes): (Vec<_>, Vec<_>) =
        aside.iter().partition(|made| made.kind == MadeKind::Table);
    // Those of a table that is aside itself go with it.
    let of_live = |made: &&&Made| tables.iter().all(|table| table.name != made.table);
    let wanted = |made: &&&Made| ASKED_FOR.iter().position(|name| *name == made.true_name());
    let asked_for = indexes
        .iter()
        .filter(of_live)
        .filter(|made| wanted(made).is_some());
    if let Some(index) = asked_for.min_by_key(wanted) {
        name_truly(tx, index)?;
        return Ok(true);
    }
    if let Some(name) = tx.staged()?.first() {
        tx.drop_one(Dropped::Staged(name))?;
        return Ok(true);
    }
    let last = last_ones(&tables);
    if !last.is_empty() {
        // They may point to each other.
        check_later(tx)?;
        for table in &last {
            tx.drop_one(Dropped::Made(table))?;
        }
        return Ok(true);
    }
    // Not before the old tables are gone: for one whose rows point to others of it, `SQLite` looks for
    // those with its index at each row that goes.
    let Some(index) = indexes.first() else {
        return Ok(false);
    };
    name_truly(tx, index)?;
    Ok(true)
}

/// An index that was built for a table that is live now.
fn name_truly(tx: &impl Sql, index: &Made) -> Result<(), DbFault> {
    free_index(tx, index.true_name())?;
    let is_there = tx.made()?.iter().any(|made| made.name == index.true_name());
    if !is_there {
        tx.lay(Laid::Truly(index))?;
    }
    tx.drop_one(Dropped::Made(index))
}

/// As few tables as can go together: no other one points to them. Mostly it is one, and more only where
/// they point to each other.
fn last_ones<'a>(tables: &[&'a Made]) -> Vec<&'a Made> {
    let with_children = |table: &&'a Made| {
        let mut together = vec![*table];
        loop {
            let points_in = |other: &&&Made| {
                let parents = other.parents();
                !together.iter().any(|one| one.name == other.name)
                    && together
                        .iter()
                        .any(|one| parents.contains(&one.name.as_str()))
            };
            let Some(child) = tables.iter().find(points_in) else {
                return together;
            };
            together.push(child);
        }
    };
    let all = tables.iter().map(with_children);
    all.min_by_key(Vec::len).unwrap_or_default()
}

/// Whether anything is left that [`clear_one`] would do.
pub fn is_cleared(database: &impl Database) -> Result<bool, DbFault> {
    database.look(|tx| Ok(tx.staged()?.is_empty() && tx.aside_of_live()?.is_empty()))
}

#[cfg(test)]
mod tests;
