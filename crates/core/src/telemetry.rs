//! What an installation tells a monitoring service of its own choice, in the form of OpenTelemetry
//! (OTLP over HTTP, as JSON).
//!
//! Nothing here has room for what someone typed: a value is a number, or a word that is written in
//! our code, or a reference that we made up. So a name or an address can't get out by mistake.

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

/// More of them in one piece of work are counted and not listed.
const MOST_CALLS: usize = 16;
const MOST_FAULTS: usize = 8;

/// One call to another service.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Called {
    /// Such as `stripe.create_payment`.
    pub step: String,
    pub fault: Option<String>,
    pub began_at: i64,
    pub ended_at: i64,
    pub tries: u8,
}

/// Something that went wrong in our own code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fault {
    /// Where, such as `jobs`.
    pub part: String,
    /// What, if it is known to hold nothing that someone typed.
    pub what: Option<String>,
    /// What the person who met it was shown.
    pub reference: Option<String>,
    pub at: i64,
}

/// What one request or one alarm did. It is filled from static words only: see [`Work::called`] and
/// [`Work::failed`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Work {
    pub statements: u32,
    pub rows_read: u64,
    pub rows_written: u64,
    /// Rows read and written in the largest transaction. Nobody else gets at the database during
    /// one, and there its time can't be measured: the clock of a Worker stands still meanwhile.
    pub most_rows: u64,
    pub calls: Vec<Called>,
    pub faults: Vec<Fault>,
    /// What is not listed above.
    pub left_out: u32,
    /// It answered that it can't do this now, and that is as it should be: before the set-up, for
    /// example. So nobody is called for it.
    pub is_expected: bool,
}

impl Work {
    /// One statement.
    pub fn ran(&mut self, rows_read: u64, rows_written: u64) {
        self.statements = self.statements.saturating_add(1);
        self.rows_read = self.rows_read.saturating_add(rows_read);
        self.rows_written = self.rows_written.saturating_add(rows_written);
    }

    pub fn rows(&self) -> u64 {
        self.rows_read.saturating_add(self.rows_written)
    }

    /// One transaction, with how many rows there were before it.
    pub fn transacted(&mut self, rows_before: u64) {
        self.most_rows = self.most_rows.max(self.rows().saturating_sub(rows_before));
    }

    pub fn called(
        &mut self,
        step: &'static str,
        fault: Option<&'static str>,
        (ended_at, took, tries): (Timestamp, SignedDuration, u8),
    ) {
        let ended_at = ended_at.as_millisecond();
        let took = i64::try_from(took.as_millis()).unwrap_or(0);
        self.add_call(Called {
            step: step.to_owned(),
            fault: fault.map(str::to_owned),
            began_at: ended_at.saturating_sub(took),
            ended_at,
            tries,
        });
    }

    pub fn failed(&mut self, part: &'static str, about: About, at: Timestamp) {
        self.add_fault(Fault {
            part: part.to_owned(),
            what: about.what,
            reference: about.reference,
            at: at.as_millisecond(),
        });
    }

    fn add_call(&mut self, call: Called) {
        if self.calls.len() < MOST_CALLS {
            self.calls.push(call);
            return;
        }
        self.left_out = self.left_out.saturating_add(1);
        // One that failed is worth more than one that went well.
        let went_well = self.calls.iter_mut().find(|call| call.fault.is_none());
        if let Some(place) = went_well.filter(|_| call.fault.is_some()) {
            *place = call;
        }
    }

    fn add_fault(&mut self, fault: Fault) {
        if self.faults.len() < MOST_FAULTS {
            self.faults.push(fault);
        } else {
            self.left_out = self.left_out.saturating_add(1);
        }
    }

    /// What another part of the same request did.
    pub fn add(&mut self, other: Self) {
        self.statements = self.statements.saturating_add(other.statements);
        self.rows_read = self.rows_read.saturating_add(other.rows_read);
        self.rows_written = self.rows_written.saturating_add(other.rows_written);
        self.most_rows = self.most_rows.max(other.most_rows);
        self.left_out = self.left_out.saturating_add(other.left_out);
        self.is_expected |= other.is_expected;
        other.calls.into_iter().for_each(|call| self.add_call(call));
        let faults = other.faults.into_iter();
        faults.for_each(|fault| self.add_fault(fault));
    }
}

/// A fault whose text holds nothing that someone typed: its type has no room for it.
pub trait Plain: std::fmt::Display {
    /// What may leave the installation, if that is less than what its own logs say.
    fn words(&self) -> String {
        self.to_string()
    }
}

impl Plain for &'static str {}

/// What may be said of a fault.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    what: Option<String>,
    reference: Option<String>,
}

impl About {
    pub fn plain(what: &dyn Plain) -> Self {
        Self {
            what: Some(what.words()),
            reference: None,
        }
    }

    #[must_use]
    pub fn known_as(self, reference: &str) -> Self {
        Self {
            reference: Some(reference.to_owned()),
            ..self
        }
    }
}

/// Who sends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sender {
    /// The name that the operator gave this installation.
    pub name: String,
    pub release: String,
    pub is_test: bool,
}

fn text(key: &str, value: &str) -> Json {
    json!({ "key": key, "value": { "stringValue": value } })
}

/// Whole numbers are texts in OTLP's JSON.
fn whole(key: &str, value: impl Into<i128>) -> Json {
    json!({ "key": key, "value": { "intValue": value.into().to_string() } })
}

fn nanoseconds(milliseconds: i64) -> String {
    i128::from(milliseconds)
        .saturating_mul(1_000_000)
        .to_string()
}

impl Sender {
    fn resource(&self) -> Json {
        let environment = if self.is_test { "test" } else { "live" };
        json!({ "attributes": [
            text("service.namespace", "openmind"),
            text("service.name", &self.name),
            text("service.version", &self.release),
            text("deployment.environment.name", environment),
        ] })
    }
}

const SCOPE: &str = "openmind";

/// 16 bytes for a trace and 8 for each part of it, in hexadecimal.
fn hexadecimal(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut text = String::new();
    for byte in bytes {
        // Writing to a text can't fail.
        write!(text, "{byte:02x}").unwrap_or_default();
    }
    text
}

/// One request, or one alarm, from its beginning to its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    /// By chance, for the trace. The ids of its parts come from it too.
    pub chance: [u8; 16],
    pub kind: Kind,
    pub began_at: Timestamp,
    pub ended_at: Timestamp,
    pub work: Work,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Request {
        method: &'static str,
        /// The address as it is written in our code, never the one that was asked for.
        route: &'static str,
        status: u16,
    },
    Alarm {
        went_well: bool,
    },
}

impl Kind {
    fn name(self) -> String {
        match self {
            Self::Request { method, route, .. } => format!("{method} {route}"),
            Self::Alarm { .. } => "alarm".to_owned(),
        }
    }

    fn is_fault(self) -> bool {
        match self {
            Self::Request { status, .. } => status >= 500,
            Self::Alarm { went_well } => !went_well,
        }
    }

    fn attributes(self) -> Vec<Json> {
        match self {
            Self::Request {
                method,
                route,
                status,
            } => vec![
                text("http.request.method", method),
                text("http.route", route),
                whole("http.response.status_code", status),
            ],
            Self::Alarm { .. } => Vec::new(),
        }
    }
}

const INTERNAL: u8 = 1;
const SERVER: u8 = 2;
const CLIENT: u8 = 3;

fn status(is_fault: bool) -> Json {
    json!({ "code": if is_fault { 2 } else { 0 } })
}

impl Seen {
    fn trace_id(&self) -> String {
        hexadecimal(&self.chance)
    }

    /// The first is the whole, and the others are its parts.
    fn span_id(&self, number: usize) -> String {
        let (_, end) = self.chance.split_at(8);
        let mut id = <[u8; 8]>::try_from(end).unwrap_or_default();
        let number = u64::try_from(number).unwrap_or(0);
        id = u64::from_be_bytes(id).wrapping_add(number).to_be_bytes();
        // All zeros would mean that there is none.
        hexadecimal(if id == [0; 8] { &[1; 8] } else { &id })
    }

    fn whole_span(&self) -> Json {
        let mut attributes = self.kind.attributes();
        attributes.extend([
            whole("openmind.db.statements", self.work.statements),
            whole("openmind.db.rows_read", self.work.rows_read),
            whole("openmind.db.rows_written", self.work.rows_written),
            whole("openmind.db.most_rows", self.work.most_rows),
        ]);
        if self.work.left_out > 0 {
            attributes.push(whole("openmind.left_out", self.work.left_out));
        }
        if self.work.is_expected {
            attributes.push(text("openmind.expected", "yes"));
        }
        let kind = match self.kind {
            Kind::Request { .. } => SERVER,
            Kind::Alarm { .. } => INTERNAL,
        };
        json!({
            "traceId": self.trace_id(),
            "spanId": self.span_id(0),
            "name": self.kind.name(),
            "kind": kind,
            "startTimeUnixNano": nanoseconds(self.began_at.as_millisecond()),
            "endTimeUnixNano": nanoseconds(self.ended_at.as_millisecond()),
            "attributes": attributes,
            "status": status(self.kind.is_fault() && !self.work.is_expected),
        })
    }

    fn call_span(&self, number: usize, call: &Called) -> Json {
        let service = call.step.split('.').next().unwrap_or_default();
        let mut attributes = vec![
            text("peer.service", service),
            whole("openmind.tries", call.tries),
        ];
        attributes.extend(call.fault.iter().map(|fault| text("error.type", fault)));
        json!({
            "traceId": self.trace_id(),
            "spanId": self.span_id(number.saturating_add(1)),
            "parentSpanId": self.span_id(0),
            "name": call.step,
            "kind": CLIENT,
            "startTimeUnixNano": nanoseconds(call.began_at),
            "endTimeUnixNano": nanoseconds(call.ended_at),
            "attributes": attributes,
            "status": status(call.fault.is_some()),
        })
    }

    fn spans(&self) -> Vec<Json> {
        let calls = self.work.calls.iter().enumerate();
        let calls = calls.map(|(number, call)| self.call_span(number, call));
        std::iter::once(self.whole_span()).chain(calls).collect()
    }

    fn records(&self) -> Vec<Json> {
        let record = |fault: &Fault| {
            let words = fault
                .what
                .as_deref()
                .unwrap_or("see the logs at Cloudflare");
            let mut attributes = vec![text("openmind.part", &fault.part)];
            let reference = fault.reference.iter();
            attributes.extend(reference.map(|reference| text("openmind.reference", reference)));
            json!({
                "timeUnixNano": nanoseconds(fault.at),
                "severityNumber": 17,
                "severityText": "ERROR",
                "body": { "stringValue": format!("{}: {words}", fault.part) },
                "attributes": attributes,
                "traceId": self.trace_id(),
                "spanId": self.span_id(0),
            })
        };
        self.work.faults.iter().map(record).collect()
    }
}

/// For `/v1/traces`.
pub fn traces(sender: &Sender, seen: &[Seen]) -> String {
    let spans: Vec<Json> = seen.iter().flat_map(Seen::spans).collect();
    json!({ "resourceSpans": [{
        "resource": sender.resource(),
        "scopeSpans": [{ "scope": { "name": SCOPE }, "spans": spans }],
    }] })
    .to_string()
}

/// For `/v1/logs`. `None` if nothing went wrong.
pub fn logs(sender: &Sender, seen: &[Seen]) -> Option<String> {
    let records: Vec<Json> = seen.iter().flat_map(Seen::records).collect();
    let body = json!({ "resourceLogs": [{
        "resource": sender.resource(),
        "scopeLogs": [{ "scope": { "name": SCOPE }, "logRecords": records }],
    }] });
    (!records.is_empty()).then(|| body.to_string())
}

/// One number at one time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gauge {
    pub name: &'static str,
    pub unit: &'static str,
    /// Which one of several, such as the name of a job.
    pub of: Option<(&'static str, String)>,
    pub value: i64,
}

impl Gauge {
    pub fn new(name: &'static str, unit: &'static str, value: impl TryInto<i64>) -> Self {
        let value = value.try_into().unwrap_or(i64::MAX);
        let of = None;
        Self {
            name,
            unit,
            of,
            value,
        }
    }
}

/// For `/v1/metrics`.
pub fn metrics(sender: &Sender, gauges: &[Gauge], at: Timestamp) -> String {
    let at = nanoseconds(at.as_millisecond());
    let metric = |gauge: &Gauge| {
        let of = gauge.of.iter();
        let attributes: Vec<Json> = of.map(|(key, name)| text(key, name)).collect();
        json!({
            "name": gauge.name,
            "unit": gauge.unit,
            "gauge": { "dataPoints": [{
                "timeUnixNano": at,
                "asInt": gauge.value.to_string(),
                "attributes": attributes,
            }] },
        })
    };
    let all: Vec<Json> = gauges.iter().map(metric).collect();
    json!({ "resourceMetrics": [{
        "resource": sender.resource(),
        "scopeMetrics": [{ "scope": { "name": SCOPE }, "metrics": all }],
    }] })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoAnswer;
    impl std::fmt::Display for NoAnswer {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("the database did not answer")
        }
    }
    impl Plain for NoAnswer {}

    fn at(milliseconds: i64) -> Timestamp {
        Timestamp::from_millisecond(milliseconds).unwrap()
    }

    fn sender() -> Sender {
        Sender {
            name: "harbour".to_owned(),
            release: "0.1.0".to_owned(),
            is_test: false,
        }
    }

    fn seen(work: Work) -> Seen {
        Seen {
            chance: [7; 16],
            kind: Kind::Request {
                method: "POST",
                route: "/api/v1/bookings/book",
                status: 503,
            },
            began_at: at(1_000),
            ended_at: at(1_250),
            work,
        }
    }

    fn read(text: &str) -> Json {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn a_request_is_one_trace_with_its_calls() {
        let mut work = Work::default();
        work.ran(12, 0);
        let took = SignedDuration::from_millis(100);
        work.called("stripe.create_payment", Some("down"), (at(1_200), took, 3));
        let sent = read(&traces(&sender(), &[seen(work)]));
        let spans = &sent["resourceSpans"][0]["scopeSpans"][0]["spans"];
        let (whole, call) = (&spans[0], &spans[1]);
        let told = json!([
            [whole["name"], whole["traceId"], whole["status"]["code"]],
            [whole["startTimeUnixNano"], whole["endTimeUnixNano"]],
            [
                call["traceId"],
                call["parentSpanId"],
                call["startTimeUnixNano"]
            ],
            [
                call["attributes"][0]["value"],
                call["attributes"][2]["value"]
            ],
        ]);
        let trace = "07".repeat(16);
        let expected = json!([
            ["POST /api/v1/bookings/book", trace, 2],
            ["1000000000", "1250000000"],
            [trace, whole["spanId"], "1100000000"],
            [{ "stringValue": "stripe" }, { "stringValue": "down" }],
        ]);
        assert_eq!(told, expected);
        assert_ne!(call["spanId"], whole["spanId"]);
    }

    #[test]
    fn a_fault_is_found_by_the_reference_that_the_person_was_shown() {
        let mut work = Work::default();
        let about = About::plain(&NoAnswer);
        work.failed("action", about.known_as("ref_1"), at(1_100));
        let all = [seen(work)];
        let sent = read(&logs(&sender(), &all).unwrap());
        let record = &sent["resourceLogs"][0]["scopeLogs"][0]["logRecords"][0];
        let words = "action: the database did not answer";
        assert_eq!(record["body"]["stringValue"], words);
        assert_eq!(record["attributes"][1]["value"]["stringValue"], "ref_1");
        assert_eq!(record["traceId"], "07".repeat(16));
        assert_eq!(logs(&sender(), &[seen(Work::default())]), None);
    }

    #[test]
    fn a_number_says_what_it_is_of() {
        let late = Gauge {
            of: Some(("work", "back_up".to_owned())),
            ..Gauge::new("openmind.job.late", "s", 90_u64)
        };
        let sent = read(&metrics(&sender(), &[late], at(5)));
        let metric = &sent["resourceMetrics"][0]["scopeMetrics"][0]["metrics"][0];
        let point = &metric["gauge"]["dataPoints"][0];
        assert_eq!(point["asInt"], "90");
        assert_eq!(point["timeUnixNano"], "5000000");
        assert_eq!(point["attributes"][0]["value"]["stringValue"], "back_up");
    }

    #[test]
    fn the_largest_transaction_counts_and_not_all_together() {
        let mut work = Work::default();
        for (read, written) in [(10, 1), (70, 2), (5, 0)] {
            let before = work.rows();
            work.ran(read, written);
            work.transacted(before);
        }
        let mut whole = Work::default();
        whole.add(work);
        let Work {
            statements,
            rows_read,
            rows_written,
            most_rows,
            ..
        } = whole;
        let found = (statements, rows_read, rows_written, most_rows);
        assert_eq!(found, (3, 85, 3, 72));
    }

    #[test]
    fn what_was_done_twenty_times_is_listed_in_part_and_counted() {
        let mut work = Work::default();
        for _ in 0..20 {
            work.called("twilio.send", None, (at(1), SignedDuration::ZERO, 1));
        }
        let mut whole = Work::default();
        whole.add(work);
        assert_eq!((whole.calls.len(), whole.left_out), (16, 4));
    }

    #[test]
    fn of_many_calls_it_keeps_those_that_failed() {
        let mut work = Work::default();
        let times = (at(5), SignedDuration::from_millis(1), 1);
        for _ in 0..20 {
            work.called("mail.send", None, times);
        }
        work.called("mail.send", Some("down"), times);
        assert_eq!((work.calls.len(), work.left_out), (MOST_CALLS, 5));
        let failed = work.calls.iter().filter(|call| call.fault.is_some());
        assert_eq!(failed.count(), 1);
    }
}
