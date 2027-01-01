//! What the examples of the actions don't reach: two clients, each group of people, each part of the
//! files to take along, and what is sent by itself.

use openmind_contract::campaigns::CountAudience;
use openmind_contract::erasing::ErasePerson;
use openmind_contract::exports::{ReadAllTables, ReadExport};
use openmind_contract::joining::{CompareRecords, JoinRecords};
use openmind_contract::reports::ListReportPeople;
use openmind_core::id::{Campaign, Person};
use openmind_core::import::ImportPart;
use openmind_core::report::PeopleBehind;
use openmind_ports::repos::campaigns::Moment;

use super::*;
use crate::marketing::campaigns::ONE_PERSON;

/// The groups in `studio.sql`, each asked about something else.
const GROUPS: u32 = 7;

pub(super) fn all(all: &Actions<'_>) {
    people_behind(all);
    two_clients(all);
    groups(all);
    files(all);
    numbers_by_email(all);
}

fn people_behind(all: &Actions<'_>) {
    for number in [PeopleBehind::Visits, PeopleBehind::PassEnded] {
        let example = ListReportPeople {
            number,
            ..ListReportPeople::example()
        };
        all.ask(&format!("report_people, {number:?}"), &example);
    }
}

/// Two without a membership, who bought passes and came often.
fn two_clients(all: &Actions<'_>) {
    let client = |number: u32| -> Id<Person> {
        format!("per_{number:010}000000000000000a").parse().unwrap()
    };
    let (keep_id, other_id) = (client(198), client(199));
    // Nothing of theirs is open, and only one of them can sign in.
    let settled = all.studio.store.0.transact(|tx| {
        let two = [keep_id.as_str().into(), other_id.as_str().into()];
        let sql = "UPDATE entitlements SET state = 'void' WHERE person_id IN (?, ?)";
        tx.run(sql, &two)?;
        let other = [other_id.as_str().into()];
        tx.run(
            "UPDATE contact_points SET sign_in = 0 WHERE person_id = ?",
            &other,
        )
    });
    settled.unwrap();
    let named = ErasePerson {
        person_id: client(198),
        typed_name: "Name198 Fam1386".into(),
    };
    all.change("erase_person, a client", &named);
    let two = CompareRecords {
        keep_id: keep_id.clone(),
        other_id: other_id.clone(),
    };
    all.ask_as_it_is("compare_records, two clients", &two);
    let two = JoinRecords { keep_id, other_id };
    all.change("join_records, two clients", &two);
}

fn groups(all: &Actions<'_>) {
    for number in 1..=GROUPS {
        let id: Id<Campaign> = format!("cmp_{number:010}000000000000000a").parse().unwrap();
        let count = CountAudience {
            campaign_id: id.clone(),
        };
        all.ask_as_it_is(&format!("count_audience, group {number}"), &count);
        let mut after = None;
        all.look_at(&format!("news to group {number}"), |repos| {
            let row = repos.campaigns().get(&id)?.unwrap();
            let today = "2027-01-01".parse().unwrap();
            let moment = Moment { now: now(), today };
            let some = (after.as_ref(), AT_ONCE / SMALLER / ONE_PERSON);
            after = repos.campaigns().among(&row, moment, some)?.last;
            Ok(after.is_some())
        });
    }
}

fn files(all: &Actions<'_>) {
    for part in ImportPart::ALL {
        for after in ["here ", "before "] {
            let wanted = ReadExport {
                part,
                after: Some(after.to_owned()),
                ..ReadExport::example()
            };
            all.ask(&format!("read_export, {after}{part:?}"), &wanted);
        }
    }
    for table in ["bookings", "journal_lines", "sessions"] {
        let wanted = ReadAllTables {
            after: Some(format!("{table} ")),
            ..ReadAllTables::example()
        };
        all.ask(&format!("read_all_tables, {table}"), &wanted);
    }
}

fn numbers_by_email(all: &Actions<'_>) {
    let pieces = Pieces::of(AT_ONCE / SMALLER);
    all.look_at("the numbers by email", |repos| {
        let owner = "per_0000000001000000000000000a".parse().unwrap();
        let until = "2026-12-31".parse().unwrap();
        let read = (now(), Some(&pieces));
        let letter = crate::telling::numbers::letter(repos, &owner, until, read);
        let has_more = pieces.go_on();
        if !has_more {
            assert!(letter?.is_some(), "the owner gets them");
        }
        Ok(has_more)
    });
}
