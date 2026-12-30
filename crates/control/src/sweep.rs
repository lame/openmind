//! The cron sweep: repairs the alarm and directory, then watches, rolls out, counts use and chases
//! unpaid bills. One step that fails does not stop the next one.

use openmind_cloud::book::{self, Book};
use openmind_cloud::cloudflare::tidy::tidy;
use openmind_cloud::health::watch;
use openmind_cloud::usage::read_usage;
use openmind_platform::ambient::{IDS, WorkerClock};
use openmind_platform::database::DurableDatabase;
use openmind_ports::ambient::Clock;
use worker::{Response, Result};

use crate::calls::bound_host;
use crate::ports::{DispatchInside, KvDirectory, ReleasePackages};
use crate::reply;
use crate::room::ControlRoom;
use crate::settings::Settings;
use crate::{DIRECTORY, DISPATCH, RELEASES};

impl ControlRoom {
    pub(crate) async fn sweep(&self) -> Result<Response> {
        let book = match self.store() {
            Ok(book) => book,
            Err(fault) => {
                worker::console_error!("control: {fault}");
                return reply::unavailable();
            }
        };
        self.sweep_alarm(book).await;
        self.sweep_directory(book).await;
        let settings = match Settings::read(self.env()) {
            Ok(settings) => Some(settings),
            Err(name) => {
                worker::console_error!("sweep: missing setting: {name}");
                None
            }
        };
        if let Some(settings) = &settings {
            self.sweep_online(book, settings).await;
        } else {
            self.sweep_roll(book).await;
        }
        self.sweep_overdue(book).await;
        reply::empty()
    }

    async fn sweep_online(&self, book: &Book<DurableDatabase>, settings: &Settings) {
        let (Ok(bucket), Ok(kv)) = (self.env().bucket(RELEASES), self.env().kv(DIRECTORY)) else {
            worker::console_error!("sweep: RELEASES or DIRECTORY is missing");
            self.sweep_roll(book).await;
            return;
        };
        let packages = ReleasePackages::new(bucket, settings.release_keys.clone());
        let directory = KvDirectory::new(kv);
        let inside = DispatchInside {
            env: self.env(),
            binding: DISPATCH,
        };
        let host = bound_host(settings, &packages, &directory, &inside);
        if let Err(fault) = watch(book, &host, &WorkerClock).await {
            worker::console_error!("sweep: watch: {fault}");
        }
        self.sweep_roll(book).await;
        if let Err(fault) = read_usage(book, &host, &WorkerClock).await {
            worker::console_error!("sweep: use: {fault}");
        }
    }

    async fn sweep_roll(&self, book: &Book<DurableDatabase>) {
        match book::roll(book, &IDS, WorkerClock.now()) {
            Ok(rolled) => {
                if let Some(release) = rolled.stopped {
                    worker::console_warn!("rollout {release} stopped: a company is ill");
                }
                if rolled.began > 0 {
                    self.wake_book_sooner().await;
                }
            }
            Err(fault) => worker::console_error!("sweep: roll: {fault}"),
        }
    }

    async fn sweep_overdue(&self, book: &Book<DurableDatabase>) {
        match book.overdue(&IDS, WorkerClock.now()) {
            Ok(report) => {
                if report.began > 0 {
                    self.wake_book_sooner().await;
                }
                if report.changed {
                    self.sweep_directory(book).await;
                }
            }
            Err(fault) => worker::console_error!("sweep: overdue: {fault}"),
        }
    }

    async fn wake_book_sooner(&self) {
        if let Err(fault) = self.set_alarm_sooner(WorkerClock.now()).await {
            worker::console_error!("sweep: alarm: {fault}");
        }
    }

    async fn sweep_alarm(&self, book: &Book<DurableDatabase>) {
        let due = match book.next_due() {
            Ok(Some(due)) => due,
            Ok(None) => return,
            Err(fault) => {
                worker::console_error!("sweep: {fault}");
                return;
            }
        };
        let existing = match self.state().storage().get_alarm().await {
            Ok(existing) => existing,
            Err(fault) => {
                worker::console_error!("sweep: {fault}");
                return;
            }
        };
        if existing.is_some() {
            return;
        }
        let now = WorkerClock.now();
        let at = if due > now { due } else { now };
        if let Err(fault) = self.set_alarm_sooner(at).await {
            worker::console_error!("sweep: {fault}");
        }
    }

    async fn sweep_directory(&self, book: &Book<DurableDatabase>) {
        let Ok(kv) = self.env().kv(DIRECTORY) else {
            worker::console_error!("sweep: DIRECTORY is missing");
            return;
        };
        let directory = KvDirectory::new(kv);
        match tidy(book, &directory).await {
            Ok(report) => {
                for name in report.unknown {
                    worker::console_warn!("{name}: in the directory but not in the book");
                }
            }
            Err(fault) => worker::console_error!("sweep: {fault}"),
        }
    }
}
