//! The reports, for one studio, for another, for all, and for one that is not there.

use openmind_contract::reports::{
    GetAttendance, GetRetention, GetSalesReport, ListReportPeople, ListReportSales,
    SetMyReportEmail,
};
use openmind_core::report::Every;

use super::super::booking::EVE;
use super::super::office::Office;
use super::super::*;
use super::{Case, Scene, missing, staff_command, staff_query};

/// Another studio, and people who are not of one place alone.
const ANOTHER_STUDIO: &str = r"
INSERT INTO studios (studio_id, style, merchant_id, slug, name, time_zone, locale, policy_json,
  state, created_at, version)
SELECT 'stu_000000000b0000000000000000', style, merchant_id, 'eleven', 'Eleven', time_zone, locale,
  policy_json, state, created_at, version
FROM studios WHERE studio_id = 'stu_00000000010000000000000000';
INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at) VALUES
  ('per_00000000050000000000000000', 'Eve', 'Hill', 'active', 0, 0),
  ('per_00000000060000000000000000', 'Flo', 'Ives', 'active', 0, 0),
  ('per_00000000070000000000000000', 'Gus', 'Hill', 'active', 0, 0);";

/// Reports of studio 1 and studio 11, of all, and of a studio that is not there.
pub fn scene() -> Scene {
    let office = Office::open();
    office.studio.script(ANOTHER_STUDIO);
    let cases = reports();
    Scene {
        office,
        cases,
        strength: Strength::Usual,
        who: &[EVE],
    }
}

fn reports() -> Vec<Case> {
    let mut cases = Vec::new();
    for number in [None, Some(1), Some(11), Some(99)] {
        let studio_id: Option<Id<openmind_core::id::Studio>> = number.map(id);
        let is_missing = number == Some(99);
        let of = |case: Case| if is_missing { missing(case) } else { case };
        let attendance = GetAttendance {
            studio_id: studio_id.clone(),
            ..GetAttendance::example()
        };
        let retention = GetRetention {
            studio_id: studio_id.clone(),
            ..GetRetention::example()
        };
        let people = ListReportPeople {
            studio_id: studio_id.clone(),
            ..ListReportPeople::example()
        };
        let sales = GetSalesReport {
            studio_id: studio_id.clone(),
            ..GetSalesReport::example()
        };
        let orders = ListReportSales {
            studio_id: studio_id.clone(),
            ..ListReportSales::example()
        };
        cases.push(of(staff_query(&attendance)));
        cases.push(of(staff_query(&retention)));
        cases.push(of(staff_query(&people)));
        cases.push(of(staff_query(&sales)));
        cases.push(of(staff_query(&orders)));
        let email = SetMyReportEmail {
            every: Some(Every::Week),
            studio_id,
        };
        cases.push(of(staff_command(&email)));
    }
    cases
}
