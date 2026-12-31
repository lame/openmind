//! What the visitors of a test see and do. They are known only by keyed hashes.

use jiff::SignedDuration;
use openmind_contract::flag_tests::{FlagTestState, MetricInfo, NoteFlagSeen, TrackFlagEvent};
use openmind_contract::flags::NoteFlagsShown;
use openmind_contract::me::Done;
use openmind_core::access::{Actor, Need};
use openmind_core::experiment::Draw;
use openmind_core::flag::{PERSON, VISITOR, Who};
use openmind_core::id::{FlagTest, Id, Person};
use openmind_core::keys::Purpose;
use openmind_core::measure::{ORDER_PAID, Tally, is_own_event};
use openmind_core::money::Cents;
use openmind_core::sign_in::after;
use openmind_core::slug::Slug;
use openmind_ports::database::DbFault;
use openmind_ports::repos::Repos;
use openmind_ports::repos::flag_tests::{Did, FlagTestRow, TestUnit};

use super::asking::{check_visitor, check_who, person};
use super::setting_of;
use super::watching::serve_at;
use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, Stop};
use crate::form::Form;
use crate::marketing::choosing::is_staff;

const EXAMPLE_VISITOR: &str = "3f1c9a52-7d0e-4b7c-9a55-1f2e3d4c5b6a";

const LONGEST_ID: usize = 64;

/// Where any page may send what it counts, as it may ask for flags.
pub const COUNTS: [&str; 3] = [
    NoteFlagSeen::FACTS.path,
    TrackFlagEvent::FACTS.path,
    NoteFlagsShown::FACTS.path,
];

/// A mark that says nothing to anyone without the root key, and is another one in each test.
fn mark(test: &Id<FlagTest>, kind: &str, key: &str, ask: &Ask<'_>) -> String {
    let whose = format!("unit {test}:{kind}:{key}");
    ask.secrets.root.mark_text(Purpose::FlagUnit, &whose)
}

/// Who looks at the page, if they signed in.
fn client<'a>(ask: &'a Ask<'_>) -> Option<&'a Id<Person>> {
    match ask.actor {
        Actor::Person { id, .. } | Actor::OnSite { person: id, .. } => Some(id),
        Actor::Visitor | Actor::Agent { .. } | Actor::Job(_) => None,
    }
}

/// The marks of whoever looks at the page: the one that counts, and that of the person.
struct Marks {
    unit: Option<String>,
    person: Option<String>,
}

impl Marks {
    fn of(test: &FlagTestRow, visitor: Option<&str>, ask: &Ask<'_>) -> Self {
        let person = client(ask).map(|id| mark(&test.id, PERSON, id.as_str(), ask));
        let unit = if test.by_person {
            person.clone()
        } else {
            visitor.map(|visitor| mark(&test.id, VISITOR, visitor, ask))
        };
        Self { unit, person }
    }
}

/// Whether the flag really gives them this. A page with a fault, or an old copy of it, could say
/// anything else, and the test would compare the wrong visitors.
fn is_given(
    test: &FlagTestRow,
    note: &NoteFlagSeen,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<bool, Stop> {
    let setting = setting_of(&test.flag, test.environment, repos)?.setting;
    let (kind, key) = if test.by_person {
        (PERSON, client(ask).map(Id::as_str))
    } else {
        (VISITOR, note.visitor.as_deref())
    };
    let serve = serve_at(&setting, test.rule.as_deref());
    let (Some(serve), Some(key), true) = (serve, key, setting.is_on) else {
        return Ok(false);
    };
    let drawn = setting.draws(&test.flag, kind, key);
    let draw = Draw::of(ask.secrets.root.mark(Purpose::FlagDraw, &drawn));
    Ok(serve.compared(draw, ask.now) == Some(note.variation.as_str()))
}

impl Command for NoteFlagSeen {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "note_flag_seen",
        path: "/api/v1/flags/seen",
        title: "What a flag gave was seen",
        description: "Counts a visitor once in the test that came with the value of the flag, when it was on their screen. Say it again after they sign in, so that what they buy counts too.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            flag_test_id: Id::example(1),
            variation: "on".to_owned(),
            visitor: Some(EXAMPLE_VISITOR.to_owned()),
            who: None,
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    /// Says nothing about what it did not count, because the page can do nothing about it.
    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        self.visitor.as_deref().map_or(Ok(()), check_visitor)?;
        self.who.as_ref().map_or(Ok(()), check_who)?;
        let test = repos.flag_tests().test(&self.flag_test_id)?;
        let test = test.filter(|test| test.state == FlagTestState::Running);
        let Some(test) = test else {
            return Ok(Done {});
        };
        if is_staff(repos, ask)? || !is_given(&test, self, repos, ask)? {
            return Ok(Done {});
        }
        let marks = Marks::of(&test, self.visitor.as_deref(), ask);
        let Some(hash) = marks.unit else {
            return Ok(Done {});
        };
        match (repos.flag_tests().unit(&test.id, &hash)?, marks.person) {
            (None, person_hash) => {
                let unit = TestUnit {
                    hash,
                    person_hash,
                    variation: self.variation.clone(),
                    seen_at: ask.now,
                };
                repos.flag_tests().add_unit(&test.id, &unit)?;
                note_first(&test, &unit, self.who.as_ref(), repos, ask)?;
            }
            (Some(unit), Some(person)) if unit.person_hash.is_none() => {
                repos.flag_tests().is_person(&test.id, &hash, &person)?;
            }
            (Some(_), _) => {}
        }
        Ok(Done {})
    }
}

/// Keeps what is known at the first view, and only then. Whether someone signs in later, and what
/// they are by then, can come from what they saw. Then it would tell the variations apart.
fn note_first(
    test: &FlagTestRow,
    unit: &TestUnit,
    who: Option<&Who>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    note_known(test, unit, who, repos, ask)?;
    client(ask).map_or(Ok(()), |person| Ok(note_before(test, unit, person, repos)?))
}

/// Keeps what the plan asks to know of a visitor. Of a person only what we know ourselves.
fn note_known(
    test: &FlagTestRow,
    unit: &TestUnit,
    who: Option<&Who>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let groups_by = &test.plan.groups_by;
    if groups_by.is_empty() {
        return Ok(());
    }
    let mut who = who.cloned().unwrap_or_default();
    who.0.remove(PERSON);
    let asks_person = groups_by.iter().any(|by| by.kind == PERSON);
    if let Some(id) = client(ask).filter(|_| asks_person) {
        who.0.insert(PERSON.to_owned(), person(id, repos, ask)?);
    }
    for by in groups_by {
        if let Some(value) = who.says(by) {
            let known = (by.name(), value);
            let known = (known.0.as_str(), known.1.as_str());
            repos.flag_tests().note_trait(&test.id, &unit.hash, known)?;
        }
    }
    Ok(())
}

/// Keeps what someone did before they saw it, for as long a time as they are watched afterwards.
fn note_before(
    test: &FlagTestRow,
    unit: &TestUnit,
    person: &Id<Person>,
    repos: &dyn Repos,
) -> Result<(), DbFault> {
    if !test.plan.judging.uses_before {
        return Ok(());
    }
    let mut metrics = repos.flag_tests().metrics()?;
    metrics
        .retain(|metric| metric.measure.knows_before() && test.plan.metrics.contains(&metric.key));
    for metric in metrics {
        let measure = &metric.measure;
        let long = SignedDuration::from_hours(measure.hours.into());
        let from = unit.seen_at.saturating_sub(long).unwrap_or(unit.seen_at);
        let tally = if measure.events().iter().any(|event| event == ORDER_PAID) {
            let store = repos.flag_tests();
            store.paid_between(person, from, unit.seen_at)?
        } else {
            let store = repos.flag_tests();
            Tally {
                times: store.booked_between(person, from, unit.seen_at)?,
                total: 0,
            }
        };
        let before = measure.value(tally);
        if before != 0 {
            repos
                .flag_tests()
                .set_before(&test.id, unit, &metric.key, before)?;
        }
    }
    Ok(())
}

/// Something that happened, for the metrics that listen to it.
#[derive(Clone, Copy)]
struct Happened<'a> {
    event: &'a str,
    amount: Option<i64>,
    /// Those that listen to it.
    metrics: &'a [MetricInfo],
}

/// Adds it to each metric of this test, if it is in time.
fn count(
    test: &FlagTestRow,
    unit: &TestUnit,
    what: Happened<'_>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    for metric in what.metrics {
        let measure = &metric.measure;
        let ends = after(
            unit.seen_at,
            SignedDuration::from_hours(measure.hours.into()),
        );
        if !test.plan.metrics.contains(&metric.key) || ask.now > ends {
            continue;
        }
        let before = repos
            .flag_tests()
            .tally(&test.id, &unit.hash, &metric.key)?;
        let was = before.map(|tally| measure.value(tally));
        let tally = measure.with(before.unwrap_or_default(), what.event, what.amount);
        if let Some(tally) = tally {
            let did = Did {
                unit,
                metric: &metric.key,
                tally,
                was,
                value: measure.value(tally),
            };
            repos.flag_tests().set_tally(&test.id, did)?;
        }
    }
    Ok(())
}

fn listening(event: &str, repos: &dyn Repos) -> Result<Vec<MetricInfo>, DbFault> {
    let mut metrics = repos.flag_tests().metrics()?;
    metrics.retain(|metric| metric.measure.events().iter().any(|own| own == event));
    Ok(metrics)
}

/// Something that only Openmind itself knows. It counts for whoever saw a test and signed in.
pub fn happened(
    person: &Id<Person>,
    event: &str,
    amount: Option<Cents>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let tests = repos.flag_tests().running()?;
    if tests.is_empty() {
        return Ok(());
    }
    let metrics = listening(event, repos)?;
    let what = Happened {
        event,
        amount: amount.map(Cents::get),
        metrics: &metrics,
    };
    for test in tests {
        let hash = mark(&test.id, PERSON, person.as_str(), ask);
        // With two browsers they are two visitors. The first one gets all of it.
        if let Some(unit) = repos.flag_tests().unit_of_person(&test.id, &hash)? {
            count(&test, &unit, what, repos, ask)?;
        }
    }
    Ok(())
}

impl Command for TrackFlagEvent {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "track_flag_event",
        path: "/api/v1/flags/track",
        title: "Something happened that a test counts",
        description: "Tells the running tests what a visitor did after they saw what a flag gave. It counts for each test that has a metric with this event. `order-paid` and `class-booked` come from Openmind itself.",
        from: CalledFrom::StudioSites,
        scope: None,
    };
    const RISK: Risk = Risk::Draft;

    fn example() -> Self {
        Self {
            event_id: "0b9d7c1e-5a34-4f0e-8d21-6c7b8a9f0e1d".to_owned(),
            event: "trial-form-sent".to_owned(),
            amount: None,
            visitor: Some(EXAMPLE_VISITOR.to_owned()),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        self.visitor.as_deref().map_or(Ok(()), check_visitor)?;
        let mut form = Form::default();
        form.check("event_id", (1..=LONGEST_ID).contains(&self.event_id.len()));
        let event = form.read::<Slug>("event", &self.event)?;
        if is_own_event(event.as_str()) {
            return Err(Refusal::wrong("event").into());
        }
        let metrics = listening(event.as_str(), repos)?;
        if metrics.is_empty() || is_staff(repos, ask)? {
            return Ok(Done {});
        }
        let what = Happened {
            event: event.as_str(),
            amount: self.amount,
            metrics: &metrics,
        };
        for test in repos.flag_tests().running()? {
            let marks = Marks::of(&test, self.visitor.as_deref(), ask);
            let Some(hash) = marks.unit else {
                continue;
            };
            let Some(unit) = repos.flag_tests().unit(&test.id, &hash)? else {
                continue;
            };
            let event = mark(&test.id, "event", &self.event_id, ask);
            if repos.flag_tests().note_event(&test.id, &event)? {
                count(&test, &unit, what, repos, ask)?;
            }
        }
        Ok(Done {})
    }
}
