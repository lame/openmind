//! Runs the operations that are due, each on its own.

use futures_util::future::join_all;
use jiff::{SignedDuration, Timestamp};
use openmind_core::offline::SealingKey;
use openmind_ports::ambient::{Clock, Entropy};
use openmind_ports::database::Database;

use super::{AT_ONCE, Book, BookFault, Job, MOST_TRIES};
use crate::operation::State;
use crate::run::{Host, NotSaved, Tools, advance};

pub async fn run_due<D: Database>(
    book: &Book<D>,
    host: &dyn Host,
    sealing: &SealingKey,
    entropy: &dyn Entropy,
    clock: &dyn Clock,
) -> Result<Option<Timestamp>, BookFault> {
    let now = clock.now();
    let jobs = book.due(now, AT_ONCE)?;
    let gang = Gang {
        host,
        sealing,
        entropy,
        clock,
    };
    let works = jobs.into_iter().map(|job| one(book, &gang, job));
    let outcomes = join_all(works).await;
    for outcome in outcomes {
        outcome?;
    }
    book.next_due()
}

struct Gang<'a> {
    host: &'a dyn Host,
    sealing: &'a SealingKey,
    entropy: &'a dyn Entropy,
    clock: &'a dyn Clock,
}

async fn one<D: Database>(book: &Book<D>, gang: &Gang<'_>, job: Job) -> Result<(), BookFault> {
    let Job {
        operation_id,
        instance,
        operation,
        revision,
        ..
    } = job;
    let mut instance = instance;
    let mut operation = operation;
    let desk = book.kept(&operation_id, revision, gang.clock);
    let tools = Tools {
        host: gang.host,
        desk: &desk,
        entropy: gang.entropy,
        sealing: gang.sealing,
    };
    for _ in 0..MOST_TRIES {
        match advance(tools, &mut instance, &mut operation).await {
            Ok(None) | Err(NotSaved) => return Ok(()),
            Ok(Some(wait)) if wait == SignedDuration::ZERO => {}
            Ok(Some(wait)) => {
                let at = gang.clock.now().checked_add(wait).unwrap_or(Timestamp::MAX);
                return wait_until(book, &operation_id, &desk, at);
            }
        }
    }
    if operation.state == State::Running {
        let at = gang.clock.now();
        return wait_until(book, &operation_id, &desk, at);
    }
    Ok(())
}

fn wait_until<D: Database>(
    book: &Book<D>,
    operation_id: &str,
    desk: &super::Kept<'_, D>,
    at: Timestamp,
) -> Result<(), BookFault> {
    match book.wait_until(operation_id, desk.revision.get(), at) {
        Err(BookFault::NotThere) => Ok(()),
        other => other,
    }
}
