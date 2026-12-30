//! What the flags give many visitors, as `openmind-core` decides it. The script for websites' own
//! servers decides again in TypeScript, and its test compares the two.

use std::collections::BTreeMap;

use jiff::{SignedDuration, Timestamp};
use openmind_core::experiment::Draw;
use openmind_core::flag::{Deciding, Decision, Known, Segment, Setting, Who, Why};
use openmind_core::keys::{Purpose, RootKey};
use serde::Deserialize;
use serde_json::{Value, json};

/// Made-up flags, and everyone they are tried for.
const FLAGS: &str = include_str!("cases.json");
/// Enough to come close to the edges of the parts.
const VISITORS: u32 = 40;

#[derive(Deserialize)]
struct Made {
    now: String,
    flags: BTreeMap<String, Setting>,
    segments: BTreeMap<String, Segment>,
    /// What is known of a visitor. Each visitor gets one of them after the other.
    known: Vec<Value>,
    /// Those with something else than a visitor and a key.
    others: Vec<Value>,
}

struct At<'a> {
    made: &'a Made,
    root: RootKey,
    now: Timestamp,
}

impl Known for At<'_> {
    fn setting(&self, flag: &str) -> Option<&Setting> {
        self.made.flags.get(flag)
    }

    fn segment(&self, segment: &str) -> Option<&Segment> {
        self.made.segments.get(segment)
    }

    fn listed(&self, _segment: &str, _who: &Who) -> Option<bool> {
        None
    }

    fn draw(&self, text: &str) -> Draw {
        Draw::of(self.root.mark(Purpose::FlagDraw, text))
    }

    fn now(&self) -> Timestamp {
        self.now
    }
}

/// What someone gets, the place that decided, and `!` where a test there would count them.
fn said(decision: &Decision<'_>) -> String {
    let place = match decision.why {
        Why::Rule { id } => id,
        Why::Otherwise => "otherwise",
        Why::Off | Why::Needs { .. } | Why::Chosen => "",
    };
    let counts = if decision.is_compared { "!" } else { "" };
    format!("{} {place}{counts}", decision.variation)
}

fn everyone(made: &Made) -> Vec<Value> {
    let known = made.known.iter().cycle();
    let visitors = (0..VISITORS).zip(known).map(|(number, known)| {
        let mut known = known.clone();
        if let Some(known) = known.as_object_mut() {
            known.insert("key".to_owned(), format!("v-{number}").into());
        }
        json!({ "visitor": known })
    });
    visitors.chain(made.others.iter().cloned()).collect()
}

/// For each flag in their order.
fn decided(at: &At<'_>, who: &Value) -> Result<Value, serde_json::Error> {
    let read: Who = serde_json::from_value(who.clone())?;
    let mut deciding = Deciding::new(&read, at);
    let all = at.made.flags.keys().map(|flag| {
        let decision = deciding.decide(flag);
        decision.as_ref().map(said).unwrap_or_default()
    });
    Ok(all.collect::<Vec<_>>().join(",").into())
}

/// The flags, the key of their draws, and one line for each visitor at each moment.
pub fn cases() -> Result<String, Box<dyn std::error::Error>> {
    let made: Made = serde_json::from_str(FLAGS)?;
    let root = || RootKey::read(&"A".repeat(43)).map_err(|_| "no key");
    let first: Timestamp = made.now.parse()?;
    let mut lines = Vec::new();
    for hours in [-1, 0, 30, 60] {
        let now = first.checked_add(SignedDuration::from_hours(hours))?;
        let at = At {
            made: &made,
            root: root()?,
            now,
        };
        for who in everyone(&made) {
            let gives = decided(&at, &who)?;
            lines.push(json!({ "now": now, "who": who, "gives": gives }).to_string());
        }
    }
    let head = json!({
        "draw_key": root()?.draw_key().reveal(),
        "flags": made.flags,
        "segments": made.segments,
    });
    let head = head.to_string();
    let head = head.strip_suffix('}').unwrap_or(&head);
    Ok(format!(
        "{head},\n\"cases\":[\n{}\n]}}\n",
        lines.join(",\n")
    ))
}
