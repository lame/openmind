//! Puts the directory in step with the book: writes what changed, removes what is gone, reports
//! what the book never knew.

use std::collections::BTreeSet;
use std::fmt;

use openmind_ports::database::Database;

use super::{Directory, Found};
use crate::book::{Address, Book, BookFault};
use crate::run::HostFault;

const TRIES: u32 = 3;

/// What one rounding of the directory did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tidied {
    pub written: Vec<String>,
    pub removed: Vec<String>,
    pub unknown: Vec<String>,
}

/// Why the directory could not be put in step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TidyFault {
    Book(BookFault),
    Directory(HostFault),
}

impl fmt::Display for TidyFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Book(fault) => fault.fmt(f),
            Self::Directory(_) => f.write_str("the directory did not answer"),
        }
    }
}

impl std::error::Error for TidyFault {}

impl From<BookFault> for TidyFault {
    fn from(fault: BookFault) -> Self {
        Self::Book(fault)
    }
}

impl From<HostFault> for TidyFault {
    fn from(fault: HostFault) -> Self {
        Self::Directory(fault)
    }
}

enum Step {
    Settled,
    Now(Found),
}

/// Brings the directory in step with the book, host name by host name.
pub async fn tidy<D: Database>(
    book: &Book<D>,
    directory: &dyn Directory,
) -> Result<Tidied, TidyFault> {
    let mut report = Tidied::default();
    let mut names = BTreeSet::new();
    for (hostname, _) in book.directory()? {
        names.insert(hostname);
    }
    for name in directory.list().await? {
        names.insert(name);
    }
    for hostname in names {
        settle(book, directory, &hostname, &mut report).await?;
    }
    Ok(report)
}

async fn settle<D: Database>(
    book: &Book<D>,
    directory: &dyn Directory,
    hostname: &str,
    report: &mut Tidied,
) -> Result<(), TidyFault> {
    let mut current = directory.get(hostname).await?;
    for _ in 0..TRIES {
        match step(book, directory, hostname, &current, report).await? {
            Step::Settled => return Ok(()),
            Step::Now(next) => current = next,
        }
    }
    Ok(())
}

async fn step<D: Database>(
    book: &Book<D>,
    directory: &dyn Directory,
    hostname: &str,
    current: &Found,
    report: &mut Tidied,
) -> Result<Step, TidyFault> {
    match book.entry(hostname)? {
        Address::Unknown => {
            remember(&mut report.unknown, hostname);
            Ok(Step::Settled)
        }
        Address::Holding => Ok(Step::Settled),
        Address::Running(entry) => {
            let wanted = Found::Entry(entry.clone());
            if *current == wanted {
                return Ok(Step::Settled);
            }
            directory.put(hostname, &entry).await?;
            remember(&mut report.written, hostname);
            Ok(Step::Now(wanted))
        }
        Address::Gone => {
            if *current == Found::Missing {
                return Ok(Step::Settled);
            }
            directory.remove(hostname).await?;
            remember(&mut report.removed, hostname);
            Ok(Step::Now(Found::Missing))
        }
    }
}

fn remember(list: &mut Vec<String>, hostname: &str) {
    if !list.iter().any(|name| name == hostname) {
        list.push(hostname.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicU64, Ordering};

    use async_trait::async_trait;
    use futures_util::FutureExt;
    use jiff::Timestamp;
    use openmind_ports::ambient::{Clock, IdSource};
    use openmind_ports::database::Database;
    use openmind_store::migrations::Before;
    use openmind_testkit::ambient::{CountedBytes, SetClock};
    use openmind_testkit::sqlite::Sqlite;

    use super::*;
    use crate::book::{self, NewAccount, NewInstance, NewOperation, ReleaseInfo};
    use crate::cloudflare::{Directory, Entry, Found};
    use crate::fake::Platform;
    use crate::operation::{Kind, Release};
    use crate::run::{Door, Hosted};
    use crate::run_due;

    const NOW: Timestamp = Timestamp::UNIX_EPOCH;
    const DOMAIN: &str = "example.com";
    const HOST: &str = "harbour-yoga.example.com";
    const OPERATOR: &str = "ops@example.com";
    const ACCOUNT: &str = "acc_harbour";

    static NEXT_ID: AtomicU64 = AtomicU64::new(1);

    struct FreshIds;

    impl IdSource for FreshIds {
        fn next(&self, prefix: &'static str) -> String {
            let number = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            format!("{prefix}_{number}")
        }
    }

    fn release(text: &str) -> Release {
        Release::parse(text).unwrap()
    }

    fn opened() -> Book<Sqlite> {
        let book = book::open(Sqlite::new().unwrap(), DOMAIN, NOW, Before::Unknown).unwrap();
        let account = NewAccount {
            account_id: ACCOUNT.to_owned(),
            company_name: "Harbour Yoga".to_owned(),
            owner_email: "owner@example.com".to_owned(),
            is_ours: false,
        };
        book.add_account(&account, OPERATOR, NOW).unwrap();
        let info = ReleaseInfo {
            release: release("1.0.0"),
            schema_version: 1,
            upgrades_from: release("1.0.0"),
            is_security: false,
            notes: "A made-up release.".to_owned(),
            archive_sha256: "sum-1.0.0".to_owned(),
        };
        book.add_release(&info, OPERATOR, NOW).unwrap();
        book.offer(&release("1.0.0"), OPERATOR, NOW).unwrap();
        book
    }

    fn add_instance(book: &Book<Sqlite>) -> String {
        let new = NewInstance {
            account_id: ACCOUNT.to_owned(),
            name: "harbour-yoga".to_owned(),
            ring: 1,
            release: release("1.0.0"),
        };
        book.make_instance(&FreshIds, &new, OPERATOR, NOW).unwrap()
    }

    fn drive(book: &Book<Sqlite>, platform: &Platform, clock: &SetClock) {
        let entropy = CountedBytes::default();
        let sealing = crate::fake::sealing_key();
        for _ in 0..500 {
            let next = run_due(book, platform, &sealing, &entropy, clock)
                .now_or_never()
                .unwrap()
                .unwrap();
            let Some(at) = next else {
                return;
            };
            if at > clock.now() {
                clock.pass(at.duration_since(clock.now()));
            }
        }
        panic!("it never ends");
    }

    fn running() -> (Book<Sqlite>, String, Platform, SetClock) {
        let book = opened();
        let id = add_instance(&book);
        let platform = Platform::default();
        let clock = SetClock::at(NOW);
        drive(&book, &platform, &clock);
        platform.is_set_up.set(true);
        (book, id, platform, clock)
    }

    fn making() -> (Book<Sqlite>, String, Platform, SetClock) {
        let book = opened();
        let id = add_instance(&book);
        (book, id, Platform::default(), SetClock::at(NOW))
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Change {
        Suspend,
        Delete,
    }

    fn begin_kind(
        book: &Book<Sqlite>,
        platform: &Platform,
        clock: &SetClock,
        id: &str,
        kind: Kind,
    ) {
        let new = NewOperation {
            instance_id: id.to_owned(),
            kind,
            sureness: crate::run::MovingSureness::Normal,
        };
        book.begin(&FreshIds, &new, OPERATOR, clock.now()).unwrap();
        drive(book, platform, clock);
    }

    fn apply(book: &Book<Sqlite>, platform: &Platform, clock: &SetClock, id: &str, change: Change) {
        match change {
            Change::Suspend => begin_kind(book, platform, clock, id, Kind::Suspend),
            Change::Delete => {
                let row = book.instance(id).unwrap().unwrap();
                if row.door != Door::Closed {
                    begin_kind(book, platform, clock, id, Kind::Suspend);
                }
                begin_kind(book, platform, clock, id, Kind::Delete);
            }
        }
    }

    #[derive(Clone)]
    enum Stored {
        Entry(Entry),
        Unreadable,
    }

    struct MadeUp<'a> {
        book: &'a Book<Sqlite>,
        platform: &'a Platform,
        clock: &'a SetClock,
        instance: &'a str,
        entries: RefCell<BTreeMap<String, Stored>>,
        on_get: Cell<Option<Change>>,
        on_put: Cell<Option<Change>>,
        puts: RefCell<Vec<Entry>>,
        removes: RefCell<Vec<String>>,
    }

    impl<'a> MadeUp<'a> {
        fn new(
            book: &'a Book<Sqlite>,
            platform: &'a Platform,
            clock: &'a SetClock,
            instance: &'a str,
        ) -> Self {
            Self {
                book,
                platform,
                clock,
                instance,
                entries: RefCell::new(BTreeMap::new()),
                on_get: Cell::new(None),
                on_put: Cell::new(None),
                puts: RefCell::new(Vec::new()),
                removes: RefCell::new(Vec::new()),
            }
        }

        fn seed(&self, hostname: &str, stored: Stored) {
            self.entries
                .borrow_mut()
                .insert(hostname.to_owned(), stored);
        }

        fn find(&self, hostname: &str) -> Found {
            self.entries
                .borrow()
                .get(hostname)
                .map_or(Found::Missing, |stored| match stored {
                    Stored::Entry(entry) => Found::Entry(entry.clone()),
                    Stored::Unreadable => Found::Unreadable,
                })
        }

        fn change(&self, change: Change) {
            apply(self.book, self.platform, self.clock, self.instance, change);
        }
    }

    #[async_trait(?Send)]
    impl Directory for MadeUp<'_> {
        async fn put(&self, hostname: &str, entry: &Entry) -> Hosted<()> {
            let stored = Stored::Entry(entry.clone());
            self.entries
                .borrow_mut()
                .insert(hostname.to_owned(), stored);
            self.puts.borrow_mut().push(entry.clone());
            if let Some(change) = self.on_put.take() {
                self.change(change);
            }
            Ok(())
        }

        async fn remove(&self, hostname: &str) -> Hosted<()> {
            self.entries.borrow_mut().remove(hostname);
            self.removes.borrow_mut().push(hostname.to_owned());
            Ok(())
        }

        async fn get(&self, hostname: &str) -> Hosted<Found> {
            let found = self.find(hostname);
            if let Some(change) = self.on_get.take() {
                self.change(change);
            }
            Ok(found)
        }

        async fn list(&self) -> Hosted<Vec<String>> {
            Ok(self.entries.borrow().keys().cloned().collect())
        }
    }

    fn run<D: Database>(book: &Book<D>, directory: &dyn Directory) -> Tidied {
        tidy(book, directory).now_or_never().unwrap().unwrap()
    }

    fn entry_of(door: Door) -> Entry {
        Entry {
            script: "harbour-yoga".to_owned(),
            door,
        }
    }

    #[test]
    fn a_suspend_while_the_entry_is_read_writes_the_closed_door() {
        let (book, id, platform, clock) = running();
        let directory = MadeUp::new(&book, &platform, &clock, &id);
        directory.seed(HOST, Stored::Entry(entry_of(Door::Open)));
        directory.on_get.set(Some(Change::Suspend));
        let report = run(&book, &directory);
        assert_eq!(directory.find(HOST), Found::Entry(entry_of(Door::Closed)));
        assert_eq!(report.written, vec![HOST.to_owned()]);
        assert_eq!(report.removed, Vec::<String>::new());
        assert_eq!(directory.puts.borrow().len(), 1);
        let doors: Vec<_> = directory.puts.borrow().iter().map(|e| e.door).collect();
        assert_eq!(doors, [Door::Closed]);
    }

    #[test]
    fn a_delete_while_an_entry_is_written_removes_it_again() {
        let (book, id, platform, clock) = running();
        let directory = MadeUp::new(&book, &platform, &clock, &id);
        directory.on_put.set(Some(Change::Delete));
        let report = run(&book, &directory);
        assert_eq!(directory.find(HOST), Found::Missing);
        assert_eq!(report.written, vec![HOST.to_owned()]);
        assert_eq!(report.removed, vec![HOST.to_owned()]);
        assert_eq!(directory.puts.borrow().len(), 1);
        assert_eq!(directory.removes.borrow().len(), 1);
    }

    #[test]
    fn a_suspend_while_an_entry_is_written_writes_the_closed_door_again() {
        let (book, id, platform, clock) = running();
        let directory = MadeUp::new(&book, &platform, &clock, &id);
        directory.on_put.set(Some(Change::Suspend));
        let report = run(&book, &directory);
        assert_eq!(directory.find(HOST), Found::Entry(entry_of(Door::Closed)));
        assert_eq!(report.written, vec![HOST.to_owned()]);
        let doors: Vec<_> = directory.puts.borrow().iter().map(|e| e.door).collect();
        assert_eq!(doors, [Door::Open, Door::Closed]);
    }

    #[test]
    fn a_delete_while_an_entry_is_read_removes_it() {
        let (book, id, platform, clock) = running();
        let directory = MadeUp::new(&book, &platform, &clock, &id);
        directory.seed(HOST, Stored::Entry(entry_of(Door::Open)));
        directory.on_get.set(Some(Change::Delete));
        let report = run(&book, &directory);
        assert_eq!(directory.find(HOST), Found::Missing);
        assert_eq!(report.removed, vec![HOST.to_owned()]);
        assert_eq!(report.written, Vec::<String>::new());
        assert_eq!(directory.removes.borrow().len(), 1);
    }

    #[test]
    fn an_unreadable_entry_is_written_over() {
        let (book, id, platform, clock) = running();
        let directory = MadeUp::new(&book, &platform, &clock, &id);
        directory.seed(HOST, Stored::Unreadable);
        let report = run(&book, &directory);
        assert_eq!(directory.find(HOST), Found::Entry(entry_of(Door::Open)));
        assert_eq!(report.written, vec![HOST.to_owned()]);
        assert_eq!(directory.puts.borrow().len(), 1);
    }

    #[test]
    fn an_unknown_name_in_the_directory_stays() {
        let (book, id, platform, clock) = running();
        let directory = MadeUp::new(&book, &platform, &clock, &id);
        let unknown = "stranger.example.com";
        let entry = Entry {
            script: "stranger".to_owned(),
            door: Door::Open,
        };
        directory.seed(unknown, Stored::Entry(entry.clone()));
        let report = run(&book, &directory);
        assert_eq!(directory.find(unknown), Found::Entry(entry));
        assert_eq!(report.unknown, vec![unknown.to_owned()]);
        assert!(!report.written.iter().any(|name| name == unknown));
        assert!(!report.removed.iter().any(|name| name == unknown));
        assert_eq!(report.written, vec![HOST.to_owned()]);
    }

    #[test]
    fn a_deleted_instance_leaves_the_directory() {
        let (book, id, platform, clock) = running();
        apply(&book, &platform, &clock, &id, Change::Delete);
        let directory = MadeUp::new(&book, &platform, &clock, &id);
        directory.seed(HOST, Stored::Entry(entry_of(Door::Closed)));
        let report = run(&book, &directory);
        assert_eq!(directory.find(HOST), Found::Missing);
        assert_eq!(report.removed, vec![HOST.to_owned()]);
        assert_eq!(directory.removes.borrow().len(), 1);
    }

    #[test]
    fn a_name_with_a_running_operation_stays() {
        let (book, id, platform, clock) = making();
        let directory = MadeUp::new(&book, &platform, &clock, &id);
        let entry = entry_of(Door::Closed);
        directory.seed(HOST, Stored::Entry(entry.clone()));
        let report = run(&book, &directory);
        assert_eq!(directory.find(HOST), Found::Entry(entry));
        assert_eq!(report.written, Vec::<String>::new());
        assert_eq!(report.removed, Vec::<String>::new());
        assert_eq!(report.unknown, Vec::<String>::new());
    }
}
