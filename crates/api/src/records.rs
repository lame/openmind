//! Where the records of this installation are. Every other file here calls it by these names, so a
//! second kind of database is a change in this file (`docs/design/29-data-store.md`).

use openmind_platform::database::DurableDatabase;
use openmind_store::repos::SqlStore;

pub type Db = DurableDatabase;
pub type Records = SqlStore<Db>;
