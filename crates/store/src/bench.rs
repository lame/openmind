//! An empty database in which a state from the ledger is put together (`docs/design/31-ledger.md`).

use std::fmt;

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_ports::backups::{Bench, Breath, Copier, Staging, StepName};
use openmind_ports::database::{Database, DbFault};

use crate::backup::begin_staging;
use crate::exchange::settle;
use crate::migrations::{self, MigrateFault};
use crate::repos::SqlStore;

pub struct EmptyOne<D, B> {
    pub store: SqlStore<D>,
    pub now: fn() -> Timestamp,
    pub breath: B,
}

impl<D, B> fmt::Debug for EmptyOne<D, B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EmptyOne(..)")
    }
}

#[async_trait(?Send)]
impl<D: Database, B: Breath> Bench for EmptyOne<D, B> {
    fn copier(&self) -> &dyn Copier {
        &self.store
    }

    fn begin_staging(&self) -> Result<Box<dyn Staging + '_>, DbFault> {
        begin_staging(&self.store.0)
    }

    async fn settle(&self, from: u32, to: u32) -> Result<(), DbFault> {
        let steps = migrations::until(to).map_err(plain)?;
        let with: (&dyn Fn() -> Timestamp, &dyn Breath) = (&self.now, &self.breath);
        settle(&self.store.0, (from, steps), with)
            .await
            .map(drop)
            .map_err(plain)
    }
}

fn plain(fault: MigrateFault) -> DbFault {
    match fault {
        MigrateFault::Db(fault) | MigrateFault::Failed { fault, .. } => fault,
        MigrateFault::NewerDatabase { .. }
        | MigrateFault::ChangedStep { .. }
        | MigrateFault::NeedsWayBack => DbFault::Corrupt {
            column: "schema_steps",
        },
    }
}

/// How many steps this release knows.
pub fn knows() -> u32 {
    u32::try_from(migrations::ALL.len()).unwrap_or(u32::MAX)
}

/// Whether this release runs this step next in a database that has seen so many.
pub fn is_next(seen: u32, step: StepName<'_>) -> bool {
    let next = usize::try_from(seen).ok();
    let next = next.and_then(|seen| migrations::ALL.get(seen));
    next.is_some_and(|next| next.name == step.name && migrations::hash(next.sql) == step.sha256)
}
