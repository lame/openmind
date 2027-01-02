//! What waits to be done in the outside world.

use jiff::Timestamp;
use openmind_core::id::{EffectRow, Id};
use openmind_ports::database::{DbFault, Sql, SqlValue};
use openmind_ports::effects::{
    ClaimedEffect, EffectRepo, EffectResult, Lanes, NewEffect, TroubleRow,
};
use openmind_ports::service::ServiceFault;

use super::SqlRepos;
use crate::columns::{at, first, json, maybe_time, number, parsed, time};
use crate::replace::RESTORED;

/// The [`Lanes`] of an effect, from what stands in its row. `APP_LANE` is the "connection:" in it.
macro_rules! lanes_of {
    () => {
        "CASE
           WHEN substr(lane, 1, 11) = 'connection:' THEN 'apps'
           WHEN kind IN ('SetUpCardAccount', 'FollowPayment', 'FollowRefund', 'ReadBalance',
             'ReadCards', 'RemoveCard') THEN 'cards'
           WHEN kind = 'SendText' THEN 'texts'
           -- It counts for long before it has anything to send, and a code to sign in with may not wait.
           WHEN kind = 'SendNumbers' THEN 'others'
           WHEN kind IN ('SendCampaign', 'SendAutoEmail', 'SendTestEmail') THEN 'marketing'
           WHEN substr(kind, 1, 4) = 'Send' OR substr(kind, 1, 6) = 'TellOf'
             OR substr(kind, 1, 6) = 'Remind' THEN 'mail'
           ELSE 'others'
         END"
    };
}
pub(crate) use lanes_of;

/// For how far ahead the next question about a payment can be planned.
const HOUR_MS: i64 = 3_600_000;

fn fault_json(fault: &ServiceFault) -> SqlValue {
    let text = serde_json::json!({ "v": 1, "fault": fault.to_string() }).to_string();
    SqlValue::Text(text)
}

/// Long enough for an alert, and too short for an email to the owners.
const HALF_AN_HOUR_MS: i64 = 1_800_000;

/// No email helps for longer, and the index needs an end to go by.
const LONGEST_HELP_MS: i64 = 30 * 86_400_000;

fn long_ago(now: i64) -> i64 {
    now.saturating_sub(LONGEST_HELP_MS)
}

/// How the fault of what is held after a restore is written.
fn held() -> SqlValue {
    SqlValue::Text(format!("%\"{RESTORED}\"%"))
}

/// Whoever still wants a code that was over by then asked for a new one.
fn forget_codes(sql: &impl Sql, over_by: i64) -> Result<(), DbFault> {
    sql.run(
        "UPDATE effects SET state = 'dropped'
         WHERE state = 'needs_person' AND give_up_at <= ?1 AND run_after > ?3
           AND coalesce(fault_json, '') NOT LIKE ?2
           AND kind IN ('SendSignInCode', 'SendSiteCode', 'SendAddressCode', 'SendCardCode')",
        &[over_by.into(), held(), long_ago(over_by).into()],
    )?;
    Ok(())
}

/// Then the other side does it, or nobody until it is settled.
fn is_moving(sql: &impl Sql) -> Result<bool, DbFault> {
    let found = sql.rows(
        "SELECT EXISTS (SELECT 1 FROM moves
           WHERE (side = 'old' AND state IN ('stopping','stopped','moved')) OR side = 'new')
         AS shut",
        &[],
        |row| Ok(row.int("shut")? == 1),
    )?;
    Ok(first(found).unwrap_or_default())
}

impl<S: Sql> EffectRepo for SqlRepos<'_, S> {
    fn add(&self, new: &NewEffect, now: Timestamp) -> Result<(), DbFault> {
        let effect = serde_json::to_string(&new.effect).map_err(|_| DbFault::TooLarge)?;
        self.0.run(
            "INSERT INTO effects
             (effect_id, kind, effect_json, merchant_id, class, once_key, repeat, lane, state,
              run_after, give_up_at, created_at)
             VALUES (?, ?, ?, ?, 'background', ?, 'safe', ?, 'waiting', ?, ?, ?)
             ON CONFLICT (once_key) DO NOTHING",
            &[
                new.id.as_str().into(),
                new.effect.kind().into(),
                effect.as_str().into(),
                new.merchant.as_ref().map(Id::as_str).into(),
                new.once_key.as_str().into(),
                new.lane.as_str().into(),
                at(new.run_after),
                at(new.give_up_at),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn claim_due(
        &self,
        now: Timestamp,
        lease_until: Timestamp,
        at_most: u8,
        lanes: Lanes,
    ) -> Result<Vec<ClaimedEffect>, DbFault> {
        if is_moving(self.0)? {
            return Ok(Vec::new());
        }
        // Ids sort by time, so the smallest id of a lane is its oldest effect. In a lane one goes
        // before the other and never both: what runs, then what was tried, then what is due, and the
        // oldest first.
        let due = self.0.rows(
            concat!(
                "SELECT effect_id, effect_json, attempt + 1 AS attempt, give_up_at FROM effects AS mine
             WHERE ((state = 'waiting' AND run_after <= ?1)
                 OR (state = 'running' AND lease_until <= ?1))
               AND ",
                lanes_of!(),
                " = ?3
               AND NOT EXISTS (
                 SELECT 1 FROM service_troubles WHERE lanes = ?3 AND rests_until > ?1)
               AND (merchant_id IS NULL OR EXISTS (
                 SELECT 1 FROM merchants AS m WHERE m.merchant_id = mine.merchant_id AND m.state = 'live'))
               AND NOT EXISTS (
                 SELECT 1 FROM effects AS other
                 WHERE other.lane = mine.lane AND other.effect_id <> mine.effect_id
                   -- One that waits for its merchant holds up nobody else.
                   AND (other.state <> 'waiting' OR other.merchant_id IS NULL OR EXISTS (
                     SELECT 1 FROM merchants AS m
                     WHERE m.merchant_id = other.merchant_id AND m.state = 'live'))
                   AND (other.state IN ('running', 'uncertain')
                     OR (mine.state = 'waiting' AND other.state = 'waiting' AND (
                       (other.attempt > 0
                         AND (mine.attempt = 0 OR other.effect_id < mine.effect_id))
                       OR (mine.attempt = 0 AND other.run_after <= ?1
                         AND other.effect_id < mine.effect_id)))))
             -- Someone sits there and waits for a code, or for the first questions about their payment. What failed before lets the others go first, or
             -- one that can never go out would hold up all while its service rests.
             ORDER BY CASE WHEN kind IN ('SendSignInCode', 'SendSiteCode', 'SendAddressCode',
               'SendCardCode') OR once_key LIKE 'follow:%:_' THEN 0 ELSE 1 END, attempt > 0, run_after, effect_id LIMIT ?2"
            ),
            &[
                at(now),
                i64::from(at_most).into(),
                lanes.as_str().into(),
            ],
            |row| {
                Ok(ClaimedEffect {
                    id: parsed(row, "effect_id")?,
                    effect: json(row, "effect_json")?,
                    attempt: number(row, "attempt")?,
                    give_up_at: time(row, "give_up_at")?,
                })
            },
        )?;
        for effect in &due {
            self.0.run(
                "UPDATE effects SET state = 'running', attempt = attempt + 1, lease_until = ?
                 WHERE effect_id = ?",
                &[at(lease_until), effect.id.as_str().into()],
            )?;
        }
        Ok(due)
    }

    fn try_mail_again(&self, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            concat!(
                "UPDATE effects SET state = 'waiting', attempt = 0, run_after = ?1
             WHERE state = 'needs_person' AND give_up_at > ?1
               AND run_after > ?3 AND coalesce(fault_json, '') NOT LIKE ?2 AND ",
                lanes_of!(),
                " = 'mail'"
            ),
            &[at(now), held(), long_ago(now.as_millisecond()).into()],
        )?;
        forget_codes(self.0, now.as_millisecond().saturating_sub(HALF_AN_HOUR_MS))
    }

    fn mail_works(&self, now: Timestamp) -> Result<(), DbFault> {
        self.try_mail_again(now)?;
        forget_codes(self.0, now.as_millisecond())?;
        self.0.run(
            concat!(
                "UPDATE effects SET state = 'failed'
             WHERE state = 'needs_person' AND run_after > ?1
               AND coalesce(fault_json, '') NOT LIKE ?2 AND ",
                lanes_of!(),
                " = 'mail'"
            ),
            &[long_ago(now.as_millisecond()).into(), held()],
        )?;
        Ok(())
    }

    fn settle(&self, id: &Id<EffectRow>, result: &EffectResult) -> Result<(), DbFault> {
        let (state, run_after, fault) = match result {
            EffectResult::Done => ("done", None, SqlValue::Null),
            EffectResult::Dropped => ("dropped", None, SqlValue::Null),
            EffectResult::Replaced(fault) => ("done", None, fault_json(fault)),
            EffectResult::TryAgain { at, fault } => ("waiting", Some(*at), fault_json(fault)),
            EffectResult::NeedsPerson(fault) => ("needs_person", None, fault_json(fault)),
            EffectResult::Failed(fault) => ("failed", None, fault_json(fault)),
        };
        self.0.run(
            "UPDATE effects SET state = ?, run_after = coalesce(?, run_after), fault_json = ?,
               lease_until = NULL
             WHERE effect_id = ? AND state = 'running'",
            &[
                state.into(),
                run_after.map(Timestamp::as_millisecond).into(),
                fault,
                id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn has_begun(&self, once_key: &str) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT EXISTS (SELECT 1 FROM effects
               WHERE once_key = ? AND state <> 'waiting') AS begun",
            &[once_key.into()],
            |row| Ok(row.int("begun")? == 1),
        )?;
        Ok(first(found).unwrap_or_default())
    }

    fn take_back(&self, once_key: &str) -> Result<bool, DbFault> {
        let taken = self.0.run(
            "DELETE FROM effects WHERE once_key = ? AND state = 'waiting' AND attempt = 0",
            &[once_key.into()],
        )?;
        Ok(taken > 0)
    }

    fn is_done(&self, once_key: &str) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT EXISTS (SELECT 1 FROM effects
               WHERE once_key = ? AND state = 'done') AS done",
            &[once_key.into()],
            |row| Ok(row.int("done")? == 1),
        )?;
        Ok(first(found).unwrap_or_default())
    }

    fn is_busy(&self, lane: &str) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT EXISTS (SELECT 1 FROM effects
               WHERE lane = ? AND state IN ('waiting', 'running', 'uncertain')) AS busy",
            &[lane.into()],
            |row| Ok(row.int("busy")? == 1),
        )?;
        Ok(first(found).unwrap_or_default())
    }

    fn hurry_lane(&self, lane: &str, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE effects SET run_after = ?2
             WHERE lane = ?1 AND state = 'waiting' AND run_after > ?2",
            &[lane.into(), at(now)],
        )?;
        Ok(())
    }

    fn hurry_lanes(&self, lanes: Lanes, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            concat!(
                "UPDATE effects SET run_after = ?2
             WHERE state = 'waiting' AND run_after > ?2 AND run_after <= ?3
               AND (attempt > 0 OR kind IN ('FollowPayment', 'FollowRefund')) AND ",
                lanes_of!(),
                " = ?1"
            ),
            &[
                lanes.as_str().into(),
                at(now),
                now.as_millisecond().saturating_add(HOUR_MS).into(),
            ],
        )?;
        Ok(())
    }

    fn trouble(&self, lanes: Lanes) -> Result<Option<TroubleRow>, DbFault> {
        let found = self.0.rows(
            "SELECT since, last_at, faults_in_a_row, rests_until FROM service_troubles
             WHERE lanes = ?",
            &[lanes.as_str().into()],
            |row| {
                Ok(TroubleRow {
                    since: time(row, "since")?,
                    last_at: time(row, "last_at")?,
                    faults_in_a_row: number(row, "faults_in_a_row")?,
                    rests_until: time(row, "rests_until")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn set_trouble(&self, lanes: Lanes, trouble: Option<&TroubleRow>) -> Result<(), DbFault> {
        let Some(row) = trouble else {
            self.0.run(
                "DELETE FROM service_troubles WHERE lanes = ?",
                &[lanes.as_str().into()],
            )?;
            return Ok(());
        };
        self.0.run(
            "INSERT INTO service_troubles (lanes, since, last_at, faults_in_a_row, rests_until)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (lanes) DO UPDATE SET since = ?2, last_at = ?3, faults_in_a_row = ?4,
               rests_until = ?5",
            &[
                lanes.as_str().into(),
                at(row.since),
                at(row.last_at),
                i64::from(row.faults_in_a_row).into(),
                at(row.rests_until),
            ],
        )?;
        Ok(())
    }

    fn next_due(&self) -> Result<Option<Timestamp>, DbFault> {
        let found = self.0.rows(
            concat!(
                "SELECT min(CASE WHEN rests_until > due THEN rests_until ELSE due END) AS due FROM (
               SELECT CASE effects.state WHEN 'waiting' THEN run_after ELSE lease_until END AS due, ",
                lanes_of!(),
                " AS lanes
               FROM effects LEFT JOIN merchants USING (merchant_id)
               WHERE effects.state IN ('waiting', 'running')
                 AND (merchant_id IS NULL OR merchants.state = 'live')) AS mine
             LEFT JOIN service_troubles USING (lanes)"
            ),
            &[],
            |row| maybe_time(row, "due"),
        )?;
        Ok(first(found).flatten())
    }

    fn how_many_run(&self, now: Timestamp) -> Result<u64, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM effects WHERE state = 'running' AND lease_until > ?",
            &[at(now)],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use openmind_ports::database::Database;
    use openmind_testkit::sqlite::Sqlite;

    use super::*;

    const KINDS: [(Lanes, &[&str]); 5] = [
        (
            Lanes::Mail,
            &[
                "RemindOfCard",
                "RemindOfVisit",
                "RemindToPost",
                "SendAddressCode",
                "SendCardCode",
                "SendLastNotice",
                "SendLive",
                "SendNotice",
                "SendReceipt",
                "SendSignInCode",
                "SendSiteCode",
                "SendTaskDay",
                "SendTeamWeek",
                "TellOfBill",
                "TellOfBookings",
                "TellOfFlag",
                "TellOfLongWeek",
                "TellOfPutOff",
                "TellOfRequest",
                "TellOfSubstitute",
                "TellOfTrouble",
            ],
        ),
        (
            Lanes::Marketing,
            &["SendAutoEmail", "SendCampaign", "SendTestEmail"],
        ),
        (Lanes::Texts, &["SendText"]),
        (
            Lanes::Cards,
            &[
                "FollowPayment",
                "FollowRefund",
                "ReadBalance",
                "ReadCards",
                "RemoveCard",
                "SetUpCardAccount",
            ],
        ),
        (
            Lanes::Others,
            &[
                "CatchUpApp",
                "DeleteFile",
                "EraseOutside",
                "FollowVideo",
                "ForgetVisitors",
                "GiveBackAccess",
                "GiveUpClip",
                "RebuildSite",
                "RemoveVideo",
                "SendNumbers",
                "TellOldSide",
                "TellServer",
                "TendLiveRoom",
            ],
        ),
    ];

    /// The names in `Effect::kind`, from its source, so that a new one cannot be left out here.
    fn names() -> Vec<&'static str> {
        let source = include_str!("../../../ports/src/effects.rs");
        let (_, kinds) = source.split_once("fn kind(&self)").unwrap();
        let (kinds, _) = kinds.split_once("\n    }\n").unwrap();
        let mut names: Vec<_> = kinds.split('"').skip(1).step_by(2).collect();
        names.sort_unstable();
        names
    }

    #[test]
    fn each_kind_goes_beside_those_of_its_own_service() {
        let mut listed: Vec<_> = KINDS
            .iter()
            .flat_map(|(_, kinds)| *kinds)
            .copied()
            .collect();
        listed.sort_unstable();
        assert_eq!(listed, names());
        let database = Sqlite::new().unwrap();
        let lanes = |kind: &str, lane: &str| {
            let ask = concat!(
                "SELECT ",
                lanes_of!(),
                " AS lanes FROM (SELECT ? AS kind, ? AS lane)"
            );
            let values = [kind.into(), lane.into()];
            let read = database.transact(|tx| tx.rows(ask, &values, |row| row.text("lanes")));
            read.unwrap().pop().unwrap()
        };
        for (wanted, kinds) in KINDS {
            for kind in kinds {
                assert_eq!(lanes(kind, "person:1"), wanted.as_str(), "{kind}");
                assert_eq!(lanes(kind, "connection:1"), "apps", "{kind}");
            }
        }
    }
}
