//! A busy feed other calendars can import: when a room is taken, and nothing about why.

use jiff::Timestamp;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Interval {
    pub start: Timestamp,
    pub end: Timestamp,
}

/// Sorted intervals, with every pair that overlaps or touches joined.
pub fn merge(intervals: &[Interval]) -> Vec<Interval> {
    let mut sorted = intervals.to_vec();
    sorted.sort_unstable();
    let mut out: Vec<Interval> = Vec::with_capacity(sorted.len());
    for next in sorted {
        match out.last_mut() {
            Some(last) if next.start <= last.end => last.end = last.end.max(next.end),
            _ => out.push(next),
        }
    }
    out
}

fn utc(at: Timestamp) -> String {
    at.strftime("%Y%m%dT%H%M%SZ").to_string()
}

/// An iCalendar document (RFC 5545) of busy blocks.
///
/// `host` makes each block's id globally unique. The id comes from the block's own times, so a
/// block keeps it from one fetch to the next.
pub fn to_ics(intervals: &[Interval], host: &str, now: Timestamp) -> String {
    let mut lines: Vec<String> = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//Openmind//Busy//EN",
        "CALSCALE:GREGORIAN",
        "METHOD:PUBLISH",
    ]
    .map(String::from)
    .to_vec();
    for Interval { start, end } in merge(intervals) {
        let (start, end) = (utc(start), utc(end));
        lines.extend([
            "BEGIN:VEVENT".into(),
            format!("UID:busy-{start}-{end}@{host}"),
            format!("DTSTAMP:{}", utc(now)),
            format!("DTSTART:{start}"),
            format!("DTEND:{end}"),
            "SUMMARY:Busy".into(),
            "TRANSP:OPAQUE".into(),
            "END:VEVENT".into(),
        ]);
    }
    lines.push("END:VCALENDAR".into());
    lines.push(String::new());
    lines.join("\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(start: &str, end: &str) -> Interval {
        let at = |clock: &str| format!("2027-01-16T{clock}:00Z").parse().unwrap();
        Interval {
            start: at(start),
            end: at(end),
        }
    }

    #[test]
    fn joins_blocks_that_overlap_or_touch() {
        let merged = merge(&[
            block("12:00", "13:00"),
            block("09:00", "11:00"),
            block("09:30", "10:00"),
            block("11:00", "11:30"),
        ]);
        assert_eq!(merged, [block("09:00", "11:30"), block("12:00", "13:00")]);
    }

    #[test]
    fn writes_the_times_and_nothing_else() {
        let now = "2027-01-15T08:00:00Z".parse().unwrap();
        let ics = to_ics(&[block("14:30", "15:30")], "example.com", now);
        assert_eq!(
            ics,
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Openmind//Busy//EN\r\n\
             CALSCALE:GREGORIAN\r\nMETHOD:PUBLISH\r\nBEGIN:VEVENT\r\n\
             UID:busy-20270116T143000Z-20270116T153000Z@example.com\r\n\
             DTSTAMP:20270115T080000Z\r\nDTSTART:20270116T143000Z\r\n\
             DTEND:20270116T153000Z\r\nSUMMARY:Busy\r\nTRANSP:OPAQUE\r\nEND:VEVENT\r\n\
             END:VCALENDAR\r\n"
        );
    }
}
