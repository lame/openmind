//! When an instance lived: from its creation until its deletion, if it ever was made.

use jiff::Timestamp;

/// Whether an instance lived at any point of `[start, end)`. One never made did not live.
pub fn lived_in(
    made_at: Option<Timestamp>,
    deleted_at: Option<Timestamp>,
    start: Timestamp,
    end: Timestamp,
) -> bool {
    let Some(made_at) = made_at else {
        return false;
    };
    made_at < end && deleted_at.is_none_or(|gone| gone >= start)
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;
    use jiff::civil::date;

    use super::*;
    use crate::month::midnight;

    const DAY: jiff::civil::Date = date(2027, 1, 15);

    #[test]
    fn it_lives_from_its_make_until_its_delete_on_the_edges_of_a_day() {
        let start = midnight(DAY);
        let end = midnight(DAY.tomorrow().unwrap());
        let late = end.checked_sub(SignedDuration::from_mins(1)).unwrap();
        assert!(lived_in(Some(late), None, start, end));
        assert!(lived_in(Some(start), None, start, end));
        assert!(!lived_in(Some(end), None, start, end));
        assert!(lived_in(Some(late), Some(start), start, end));
        let just_before = start.checked_sub(SignedDuration::from_millis(1)).unwrap();
        assert!(!lived_in(Some(late), Some(just_before), start, end));
        assert!(lived_in(Some(late), Some(end), start, end));
        assert!(!lived_in(None, None, start, end));
    }

    #[test]
    fn a_month_uses_the_same_edges() {
        let start = midnight(date(2027, 1, 1));
        let end = midnight(date(2027, 2, 1));
        let made = midnight(date(2027, 1, 6));
        let gone = end.checked_sub(SignedDuration::from_nanos(1)).unwrap();
        assert!(lived_in(Some(made), Some(gone), start, end));
        assert!(!lived_in(Some(end), None, start, end));
    }
}
