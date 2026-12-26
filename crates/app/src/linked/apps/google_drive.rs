//! The money report of each month that is over, as a table in a folder that we make in the studio's
//! Google account.
//!
//! Only sums go there: never a client, or what one of them paid.

use std::collections::{BTreeMap, BTreeSet};

use async_trait::async_trait;
use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp, ToSpan};
use openmind_core::books::{Group, Line};
use openmind_core::csv::{self, Cell};
use openmind_core::id::{Connection, Id, Merchant};
use openmind_core::keys::hex;
use openmind_core::money::Cents;
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::linked::{OurFolder, Put};
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::linked::{FolderFile, LinkRow};
use openmind_ports::repos::{Ending, Repos};
use openmind_ports::service::{FaultKind, SafeCode, ServiceFault, Written};
use sha2::{Digest, Sha256};

use super::{ConnectedApp, Reached, Standing, Turn};
use crate::words::books::{account, report as books_words};
use crate::words::{Language, language};

/// How many months back.
const MONTHS: i32 = 12;
/// In one turn, so other apps get theirs.
const FILES_AT_ONCE: usize = 6;
/// Adding up a month reads all its entries, so one that can still change is looked at once a day.
const LOOKS_EVERY: SignedDuration = SignedDuration::from_hours(24);
/// What Google did not take is tried again after this.
const REFUSED_FOR: SignedDuration = SignedDuration::from_hours(6);

/// Google says no with these for the whole account or the registered app. Any other no is about the
/// one file.
const ABOUT_ALL: [&str; 6] = [
    "accessNotConfigured",
    "accountDisabled",
    "activeItemCreationLimitExceeded",
    "dailyLimitExceeded",
    "domainPolicy",
    "storageQuotaExceeded",
];

/// Version 1.
pub struct First;

/// One month of one merchant.
struct Report {
    key: String,
    merchant: MerchantRow,
    first: Date,
    last: Date,
    is_closed: bool,
    /// What we know of its file.
    file: Option<FolderFile>,
}

#[derive(Default)]
struct Todo {
    /// The newest month first.
    reports: Vec<Report>,
    /// Google did not take some of it lately.
    is_refused: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    Nothing,
    Look,
    Waits,
}

fn need(file: Option<&FolderFile>, is_closed: bool, now: Timestamp) -> Need {
    let Some(file) = file else {
        return Need::Look;
    };
    if file.is_final {
        return Need::Nothing;
    }
    if let Some(at) = file.refused_at {
        let is_over = after(at, REFUSED_FOR) <= now;
        return if is_over { Need::Look } else { Need::Waits };
    }
    if is_closed || after(file.checked_at, LOOKS_EVERY) <= now {
        Need::Look
    } else {
        Need::Nothing
    }
}

/// The months that are over by the clock of the merchant, with their first and last days. The
/// newest comes first.
fn months(today: Date) -> impl Iterator<Item = (Date, Date)> {
    let this = today.first_of_month();
    (1..=MONTHS).filter_map(move |back| {
        let first = this.checked_sub(back.months()).ok()?;
        Some((first, first.last_of_month()))
    })
}

fn key(merchant: &Id<Merchant>, first: Date) -> String {
    format!("money/{merchant}/{}", first.strftime("%Y-%m"))
}

/// The months that got a table while they were open, and were closed only after they had left the
/// last `MONTHS`. Each is written a last time.
fn closed_late<'a>(
    merchant: &'a Id<Merchant>,
    closed: Option<Date>,
    files: &'a BTreeMap<String, FolderFile>,
) -> impl Iterator<Item = (Date, Date)> + 'a {
    let begin = format!("money/{merchant}/");
    let open = files.values().filter(|file| !file.is_final);
    open.filter_map(move |file| {
        let month = file.key.strip_prefix(&begin)?;
        let first: Date = format!("{month}-01").parse().ok()?;
        Some((first, first.last_of_month()))
    })
    .filter(move |(_, last)| closed.is_some_and(|closed| closed >= *last))
}

/// Which months to look at. It adds nothing up.
fn todo(link: &Id<Connection>, repos: &dyn Repos, now: Timestamp) -> Result<Todo, DbFault> {
    let files = repos.folder_files().in_folder(link)?.into_iter();
    let mut files: BTreeMap<_, _> = files.map(|file| (file.key.clone(), file)).collect();
    let mut todo = Todo::default();
    for merchant in repos.books().merchants()? {
        let closed = repos.books().closed_through(&merchant.id)?;
        let wanted: BTreeSet<_> = months(merchant.zone.day(now))
            .chain(closed_late(&merchant.id, closed, &files))
            .collect();
        for (first, last) in wanted {
            let key = key(&merchant.id, first);
            let is_closed = closed.is_some_and(|closed| closed >= last);
            let file = files.remove(&key);
            match need(file.as_ref(), is_closed, now) {
                Need::Nothing => {}
                Need::Waits => todo.is_refused = true,
                Need::Look => todo.reports.push(Report {
                    key,
                    merchant: merchant.clone(),
                    first,
                    last,
                    is_closed,
                    file,
                }),
            }
        }
    }
    todo.reports
        .sort_by_key(|report| std::cmp::Reverse(report.first));
    Ok(todo)
}

/// The lines of one group, each with its name.
fn lines(
    totals: &[Line],
    group: Group,
    (names, language): (&BTreeMap<Id<Merchant>, String>, Language),
) -> Vec<(String, Cents)> {
    let of_group = totals.iter().filter(|line| line.account.group() == group);
    of_group
        .map(|line| {
            let name = account(&line.account, language);
            let other = line.account.other_merchant().and_then(|id| names.get(id));
            let name = other.map_or_else(|| name.to_owned(), |other| format!("{name}: {other}"));
            (name, line.plain())
        })
        .collect()
}

fn sum(lines: &[(String, Cents)]) -> Result<Cents, DbFault> {
    Cents::sum(lines.iter().map(|(_, amount)| *amount)).map_err(|_| DbFault::TooLarge)
}

/// The report as a table, and the name of its file. `None` for a month without any entry.
fn written(report: &Report, repos: &dyn Repos) -> Result<Option<(String, String)>, DbFault> {
    let books = repos.books();
    let merchant = &report.merchant;
    // Entries that add up to nothing are entries: what stood in the table before is wrong now.
    if !books.has_entries(&merchant.id, report.first, report.last)? {
        return Ok(None);
    }
    let Some(company) = repos.company().get()? else {
        return Ok(None);
    };
    let earned = books.totals(&merchant.id, Some(report.first), report.last)?;
    let standing = books.totals(&merchant.id, None, report.last)?;
    let language = language(&company.default_locale);
    let words = books_words(language);
    let names = books.merchants()?.into_iter();
    let names = names.map(|merchant| (merchant.id, merchant.name)).collect();
    let of = |totals: &[Line], group| lines(totals, group, (&names, language));
    let income = of(&earned, Group::Income);
    let costs = of(&earned, Group::Cost);
    let (came, cost) = (sum(&income)?, sum(&costs)?);
    let result = came.minus(cost).map_err(|_| DbFault::TooLarge)?;

    let month = report.first.strftime("%Y-%m").to_string();
    let currency = merchant.currency.to_string();
    let state = if report.is_closed {
        words.closed
    } else {
        words.open
    };
    let mut table = Table::default();
    table.text(&[words.title, &merchant.name]);
    table.text(&[words.month, &month]);
    table.text(&[state]);
    table.part((words.income, &currency), &income);
    table.amount(words.income, came);
    table.part((words.costs, &currency), &costs);
    table.amount(words.costs, cost);
    table.part((words.result, &currency), &[]);
    table.amount(words.result, result);
    table.part((words.has, &currency), &of(&standing, Group::Has));
    table.part((words.owes, &currency), &of(&standing, Group::Owes));
    let name = format!("{month} {}, {}.csv", words.title, merchant.name);
    Ok(Some((name, csv::file(&table.0))))
}

#[derive(Default)]
struct Table(Vec<Vec<Cell>>);

impl Table {
    fn text(&mut self, cells: &[&str]) {
        let cells = cells.iter().map(|&cell| Cell::Text(cell.to_owned()));
        self.0.push(cells.collect());
    }

    fn amount(&mut self, name: &str, amount: Cents) {
        let name = Cell::Text(name.to_owned());
        self.0.push(vec![name, Cell::Number(amount.to_string())]);
    }

    /// An empty row, a heading, and a row for each line.
    fn part(&mut self, (title, currency): (&str, &str), lines: &[(String, Cents)]) {
        self.text(&[]);
        self.text(&[title, currency]);
        for (name, amount) in lines {
            self.amount(name, *amount);
        }
    }
}

fn hash(text: &str) -> String {
    let digest: [u8; 32] = Sha256::digest(text.as_bytes()).into();
    hex(&digest)
}

fn keep(turn: &Turn<'_>, file: &FolderFile) -> Result<(), DbFault> {
    turn.store.change(&mut |repos| {
        repos.folder_files().put_in_folder(&turn.link.id, file)?;
        Ok(Ending::Keep)
    })?;
    Ok(())
}

/// The id of a file that may not be there yet. It is written down before the file is added, so a
/// lost answer gives no second one.
async fn added(
    turn: &Turn<'_>,
    folder: OurFolder<'_>,
    (file, name): (&FolderFile, &str),
) -> Result<Result<(String, Put), ServiceFault>, DbFault> {
    let drive = turn.apps.google_drive();
    if let Some(id) = file.file.as_ref().filter(|_| !file.content_hash.is_empty()) {
        return Ok(Ok((id.clone(), Put::Done)));
    }
    let id = match &file.file {
        Some(id) => id.clone(),
        None => match drive.new_id(folder.access).await {
            Ok(id) => id,
            Err(fault) => return Ok(Err(fault)),
        },
    };
    let begun = FolderFile {
        file: Some(id.clone()),
        content_hash: String::new(),
        // So that it is looked at again if this is all that gets done.
        checked_at: Timestamp::UNIX_EPOCH,
        ..file.clone()
    };
    keep(turn, &begun)?;
    Ok(match drive.add(folder, &id, name).await {
        Written::Done(put) => Ok((id, put)),
        Written::Maybe(fault) | Written::Not(fault) => Err(fault),
    })
}

/// Sends the table. Answers whether what it goes to is still there.
async fn send(
    turn: &Turn<'_>,
    folder: OurFolder<'_>,
    file: &mut FolderFile,
    (name, table): (&str, &str),
) -> Result<Result<Put, ServiceFault>, DbFault> {
    let id = match added(turn, folder, (file, name)).await? {
        Ok((id, Put::Done)) => id,
        Ok((_, Put::PlaceGone)) => return Ok(Ok(Put::PlaceGone)),
        Err(fault) => return Ok(Err(fault)),
    };
    file.file = Some(id.clone());
    let filled = turn.apps.google_drive().fill(folder.access, &id, table);
    Ok(match filled.await {
        // A person removed this one file. It is theirs, so we make no other.
        Written::Done(Put::PlaceGone) => {
            file.is_final = true;
            Ok(Put::Done)
        }
        Written::Done(Put::Done) => Ok(Put::Done),
        Written::Maybe(fault) | Written::Not(fault) => Err(fault),
    })
}

fn is_about_one(fault: &ServiceFault) -> bool {
    let code = fault.code.as_ref().map_or("", SafeCode::as_str);
    fault.kind == FaultKind::Refused && !ABOUT_ALL.contains(&code)
}

async fn take(
    report: &Report,
    folder: OurFolder<'_>,
    turn: &Turn<'_>,
) -> Result<Result<Put, ServiceFault>, DbFault> {
    let now = turn.clock.now();
    let mut text = None;
    turn.store.look(&mut |repos| {
        text = written(report, repos)?;
        Ok(())
    })?;
    let known = report.file.clone().unwrap_or_else(|| FolderFile {
        key: report.key.clone(),
        file: None,
        content_hash: String::new(),
        is_final: false,
        checked_at: now,
        refused_at: None,
    });
    let mut file = FolderFile {
        is_final: report.is_closed,
        checked_at: now,
        refused_at: None,
        ..known
    };
    let content_hash = text
        .as_ref()
        .map_or_else(String::new, |(_, table)| hash(table));
    if let Some((name, table)) = text.filter(|_| content_hash != file.content_hash) {
        let mut sent = FolderFile {
            is_final: false,
            ..file.clone()
        };
        match send(turn, folder, &mut sent, (&name, &table)).await? {
            Ok(Put::Done) => {
                file.is_final |= sent.is_final;
                file.file = sent.file;
                file.content_hash = content_hash;
            }
            Ok(Put::PlaceGone) => return Ok(Ok(Put::PlaceGone)),
            // Something about this one file. It must not keep the others waiting.
            Err(fault) if is_about_one(&fault) => {
                file.file = sent.file;
                file.is_final = false;
                file.refused_at = Some(now);
            }
            Err(fault) => return Ok(Err(fault)),
        }
    }
    keep(turn, &file)?;
    Ok(Ok(Put::Done))
}

#[async_trait(?Send)]
impl ConnectedApp for First {
    fn standing(
        &self,
        link: &LinkRow,
        repos: &dyn Repos,
        now: Timestamp,
    ) -> Result<Standing, DbFault> {
        // The folder appears at once, also in a studio without a month that is over.
        if link.place.is_none() {
            return Ok(Standing::Behind);
        }
        let todo = todo(&link.id, repos, now)?;
        Ok(match (todo.reports.is_empty(), todo.is_refused) {
            (false, _) => Standing::Behind,
            (true, true) => Standing::LevelButRefused,
            (true, false) => Standing::Level,
        })
    }

    /// There is no earlier version.
    fn take_over(&self, _: &LinkRow, _: &dyn Repos) -> Result<(), DbFault> {
        Ok(())
    }

    async fn make_place(&self, turn: &Turn<'_>) -> Result<Result<String, ServiceFault>, DbFault> {
        let mut name = None;
        turn.store.look(&mut |repos| {
            name = repos.company().get()?.map(|company| company.name);
            Ok(())
        })?;
        let name = name.ok_or(DbFault::Corrupt { column: "company" })?;
        Ok(
            match turn.apps.google_drive().make(turn.access, &name).await {
                Written::Done(id) => Ok(id),
                Written::Maybe(fault) | Written::Not(fault) => Err(fault),
            },
        )
    }

    async fn catch_up(
        &self,
        turn: &Turn<'_>,
        place: &str,
    ) -> Result<Result<Reached, ServiceFault>, DbFault> {
        let mut reports = Vec::new();
        turn.store.look(&mut |repos| {
            reports = todo(&turn.link.id, repos, turn.clock.now())?.reports;
            Ok(())
        })?;
        if reports.is_empty() {
            return Ok(Ok(Reached::All));
        }
        let folder = OurFolder {
            access: turn.access,
            id: place,
        };
        // What is put in a folder in the bin is lost with it, and Google does not say so.
        match turn.apps.google_drive().is_there(folder).await {
            Ok(true) => {}
            Ok(false) => return Ok(Ok(Reached::PlaceGone)),
            Err(fault) => return Ok(Err(fault)),
        }
        let is_all = reports.len() <= FILES_AT_ONCE;
        for report in reports.iter().take(FILES_AT_ONCE) {
            if turn.clock.now() > turn.until {
                return Ok(Ok(Reached::Some));
            }
            match take(report, folder, turn).await? {
                Ok(Put::Done) => {}
                Ok(Put::PlaceGone) => return Ok(Ok(Reached::PlaceGone)),
                Err(fault) => return Ok(Err(fault)),
            }
        }
        Ok(Ok(if is_all { Reached::All } else { Reached::Some }))
    }

    fn forget(&self, link: &Id<Connection>, repos: &dyn Repos) -> Result<(), DbFault> {
        repos.folder_files().forget_folder(link)
    }
}
