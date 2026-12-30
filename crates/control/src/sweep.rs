//! The cron sweep: restores an alarm that was lost and puts the directory in step with the book.

use openmind_cloud::book::Book;
use openmind_cloud::cloudflare::tidy::tidy;
use openmind_platform::ambient::WorkerClock;
use openmind_platform::database::DurableDatabase;
use openmind_ports::ambient::Clock;
use worker::{Response, Result};

use crate::DIRECTORY;
use crate::ports::KvDirectory;
use crate::reply;
use crate::room::ControlRoom;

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
        reply::empty()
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
