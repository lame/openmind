//! Reading when each instance was made and deleted.

use jiff::Timestamp;
use openmind_ports::database::{DbFault, Sql};

use super::rows::maybe_time;

/// One instance and the ends of its life, from its done create and delete operations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstanceLife {
    pub instance_id: String,
    pub name: String,
    pub account_id: String,
    pub made_at: Option<Timestamp>,
    pub deleted_at: Option<Timestamp>,
}

pub(crate) fn read_lives(tx: &impl Sql) -> Result<Vec<InstanceLife>, DbFault> {
    tx.rows(
        "SELECT i.instance_id AS instance_id, i.name AS name, i.account_id AS account_id,
                (SELECT max(o.ended_at) FROM operations o
                 WHERE o.instance_id = i.instance_id AND o.kind IN ('create','move_in')
                   AND o.state = 'done') AS made_at,
                (SELECT max(o.ended_at) FROM operations o
                 WHERE o.instance_id = i.instance_id AND o.kind = 'delete'
                   AND o.state = 'done') AS deleted_at,
                i.moved_at AS moved_at
         FROM instances i ORDER BY i.number",
        &[],
        |row| {
            let deleted_at = maybe_time(row, "deleted_at")?;
            let moved_at = maybe_time(row, "moved_at")?;
            let gone_at = match (deleted_at, moved_at) {
                (Some(deleted), Some(moved)) => Some(deleted.min(moved)),
                (deleted, moved) => deleted.or(moved),
            };
            Ok(InstanceLife {
                instance_id: row.text("instance_id")?,
                name: row.text("name")?,
                account_id: row.text("account_id")?,
                made_at: maybe_time(row, "made_at")?,
                deleted_at: gone_at,
            })
        },
    )
}
