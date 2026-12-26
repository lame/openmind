//! An iCalendar file (RFC 5545), so a client can put what they booked in their own calendar.

use jiff::Timestamp;

use super::visit::Visit;

/// A line may be this long, in bytes. What is longer goes on in the next, after a space.
const LONGEST_LINE: usize = 74;

fn stamp(at: Timestamp) -> String {
    at.strftime("%Y%m%dT%H%M%SZ").to_string()
}

fn text(words: &str) -> String {
    let words = words.replace('\\', "\\\\").replace(';', "\\;");
    let words = words.replace(',', "\\,").replace('\r', "");
    words.replace('\n', "\\n")
}

fn fold(line: &str) -> String {
    let mut folded = String::new();
    let mut long = 0_usize;
    for letter in line.chars() {
        let next = long.saturating_add(letter.len_utf8());
        if next > LONGEST_LINE {
            folded.push_str("\r\n ");
            long = letter.len_utf8().saturating_add(1);
        } else {
            long = next;
        }
        folded.push(letter);
    }
    folded.push_str("\r\n");
    folded
}

fn event(visit: &Visit, now: Timestamp) -> Vec<String> {
    let mut lines = vec![
        "BEGIN:VEVENT".to_owned(),
        // The same for every email about this booking, so a new time replaces the old one.
        format!("UID:{}@openmind", visit.booking),
        format!("SEQUENCE:{}", visit.edition),
        format!("DTSTAMP:{}", stamp(now)),
        format!("DTSTART:{}", stamp(visit.starts_at)),
        format!("DTEND:{}", stamp(visit.ends_at)),
        format!("SUMMARY:{}", text(&visit.what)),
    ];
    if let Some(address) = &visit.address {
        lines.push(format!("LOCATION:{}", text(address)));
    }
    lines.push("END:VEVENT".to_owned());
    lines
}

/// `None` if there is nothing to put in it.
pub(super) fn file<'a>(visits: impl Iterator<Item = &'a Visit>, now: Timestamp) -> Option<String> {
    let events: Vec<_> = visits.flat_map(|visit| event(visit, now)).collect();
    if events.is_empty() {
        return None;
    }
    let head = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//Openmind//Bookings//EN",
        "METHOD:PUBLISH",
    ];
    let head = head.into_iter().map(str::to_owned);
    let lines = head.chain(events).chain(["END:VCALENDAR".to_owned()]);
    Some(lines.map(|line| fold(&line)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_are_folded_between_letters_and_signs_are_escaped() {
        assert_eq!(
            text("Yoga; slow, warm\n\\o/"),
            "Yoga\\; slow\\, warm\\n\\\\o/"
        );
        let folded = fold(&"é".repeat(60));
        let lines: Vec<_> = folded.trim_end().split("\r\n").collect();
        assert!(lines.iter().all(|line| line.len() <= 75), "{lines:?}");
        assert_eq!(folded.replace("\r\n ", "").trim_end(), "é".repeat(60));
    }
}
