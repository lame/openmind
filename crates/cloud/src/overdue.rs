//! What happens when a company does not pay. Its clients can always see and keep their bookings, and
//! it can always export its data.

use jiff::civil::Date;
use serde::Serialize;

use crate::run::Door;
use crate::words::words;

const READ_ONLY_AFTER: i32 = 21;
const SUSPENDED_AFTER: i32 = 60;
/// Of being suspended.
const KEPT_FOR: i32 = 90;
const NOTICES: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    Paid,
    /// Reminders go out, and everything works.
    Reminded,
    ReadOnly,
    Suspended,
    /// A person may delete it now. Nothing does that by itself.
    MayBeDeleted,
}

words! {
    Standing {
        Paid = "paid",
        Reminded = "reminded",
        ReadOnly = "read_only",
        Suspended = "suspended",
        MayBeDeleted = "may_be_deleted",
    }; read
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DoorBy {
    Operator,
    Payment,
}

words! {
    DoorBy {
        Operator = "operator",
        Payment = "payment",
    }; read
}

/// The door a standing asks for.
pub fn door_for(standing: Standing) -> Door {
    match standing {
        Standing::Paid | Standing::Reminded => Door::Open,
        Standing::ReadOnly => Door::ReadOnly,
        Standing::Suspended | Standing::MayBeDeleted => Door::Closed,
    }
}

fn openness(door: Door) -> u8 {
    match door {
        Door::Closed => 0,
        Door::ReadOnly => 1,
        Door::Open => 2,
    }
}

pub fn is_more_open(wanted: Door, current: Door) -> bool {
    openness(wanted) > openness(current)
}

/// The less open of two doors.
pub fn less_open(one: Door, other: Door) -> Door {
    if openness(one) <= openness(other) {
        one
    } else {
        other
    }
}

/// `due_on` is the day the oldest open invoice was to be paid. `notices` counts those that said the
/// data will be deleted.
pub fn standing(due_on: Option<Date>, today: Date, notices: u32) -> Standing {
    let Some(due_on) = due_on else {
        return Standing::Paid;
    };
    let late = today.since(due_on).map_or(0, |span| span.get_days());
    if late <= 0 {
        Standing::Paid
    } else if late < READ_ONLY_AFTER {
        Standing::Reminded
    } else if late < SUSPENDED_AFTER {
        Standing::ReadOnly
    } else if late < SUSPENDED_AFTER.saturating_add(KEPT_FOR) || notices < NOTICES {
        Standing::Suspended
    } else {
        Standing::MayBeDeleted
    }
}

#[cfg(test)]
mod tests {
    use jiff::ToSpan;
    use jiff::civil::date;

    use super::*;

    #[test]
    fn each_step_comes_on_its_day_and_deleting_needs_three_notices() {
        let due = date(2027, 1, 31);
        let after = |days: i32, notices| standing(Some(due), due + days.days(), notices);
        assert_eq!(standing(None, due, 0), Standing::Paid);
        let steps = [
            (0, Standing::Paid),
            (1, Standing::Reminded),
            (20, Standing::Reminded),
            (21, Standing::ReadOnly),
            (59, Standing::ReadOnly),
            (60, Standing::Suspended),
            (149, Standing::Suspended),
            (150, Standing::MayBeDeleted),
        ];
        for (days, wanted) in steps {
            assert_eq!(after(days, 3), wanted, "{days}");
        }
        assert_eq!(after(400, 2), Standing::Suspended);
    }
}
