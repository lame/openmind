//! In which order companies get a release: our own test company, then rings 1 to 3.

use jiff::{SignedDuration, Timestamp};

/// Healthy numbers for this long let the next ring begin.
const WATCHED_FOR: SignedDuration = SignedDuration::from_hours(24);
const LAST_RING: u8 = 3;

/// How the companies of a ring are with the release.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ring {
    pub companies: u32,
    /// Run it, and are healthy.
    pub well: u32,
    /// Went back, or are not healthy.
    pub ill: u32,
    /// When the last of them got it.
    pub since: Option<Timestamp>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Its companies may get it now.
    Ring(u8),
    Wait,
    /// Nobody else gets it until a person has looked.
    Stop,
    Done,
}

/// What comes after `ring`. A security release does not wait for a day, but it also stops where one
/// company is ill.
pub fn after(ring: u8, how: &Ring, is_security: bool, now: Timestamp) -> Next {
    if how.ill > 0 {
        return Next::Stop;
    }
    let was_watched = how
        .since
        .is_some_and(|since| is_security || now.duration_since(since) >= WATCHED_FOR);
    if how.companies > 0 && (how.well < how.companies || !was_watched) {
        return Next::Wait;
    }
    if ring >= LAST_RING {
        return Next::Done;
    }
    Next::Ring(ring.saturating_add(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Timestamp = Timestamp::UNIX_EPOCH;

    fn ring(well: u32, ill: u32, hours: i64) -> Ring {
        let ago = SignedDuration::from_hours(hours);
        Ring {
            companies: 3,
            well,
            ill,
            since: NOW.checked_sub(ago).ok(),
        }
    }

    #[test]
    fn the_next_ring_waits_for_a_healthy_day() {
        assert_eq!(after(1, &ring(3, 0, 23), false, NOW), Next::Wait);
        assert_eq!(after(1, &ring(3, 0, 24), false, NOW), Next::Ring(2));
        assert_eq!(after(1, &ring(2, 0, 48), false, NOW), Next::Wait);
        assert_eq!(after(3, &ring(3, 0, 24), false, NOW), Next::Done);
    }

    #[test]
    fn one_ill_company_stops_it_for_all_also_when_it_is_urgent() {
        assert_eq!(after(0, &ring(2, 1, 48), false, NOW), Next::Stop);
        assert_eq!(after(0, &ring(2, 1, 0), true, NOW), Next::Stop);
        assert_eq!(after(0, &ring(3, 0, 0), true, NOW), Next::Ring(1));
    }

    #[test]
    fn a_ring_without_companies_holds_nobody_up() {
        assert_eq!(after(2, &Ring::default(), false, NOW), Next::Ring(3));
    }
}
