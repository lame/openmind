//! Wages that were released or paid are not paid again after a restore.

use super::*;

#[test]
fn wages_that_were_paid_since_stay_paid() {
    let office = Office::pays();
    office.gave(1, "2026-12-29", &["attended"]);
    done(office.act(ANA, &agreed(flat(5_000))));
    let before = office.studio.copy(office.now);
    done(office.adds_extra(TUESDAY, 700));
    done(office.releases(CY, TUESDAY, 5_700));
    let released = office.studio.copy(office.now);
    let sum = office.owed().items.remove(0);
    let by_bank = Some((Date::constant(2027, 1, 4), PaidHow::Bank));
    done(office.marks(&sum, by_bank));
    let shown = office.bos(TUESDAY);
    for copy in [&released, &before] {
        office.studio.put_back(copy, office.now);
        assert_eq!(office.bos(TUESDAY), shown);
        assert_eq!(office.pay_in_books(), [5_700, 0, -5_700, 0]);
        refused(office.marks(&sum, by_bank), ProblemCode::WrongMoment);
        let again = office.releases(CY, TUESDAY, 5_700);
        refused(again, ProblemCode::WrongMoment);
        // The extra counts as paid, and nobody takes it back with the next wages.
        let extras = "SELECT count(*) AS n FROM pay_extras WHERE removed_at IS NULL";
        assert_eq!(office.studio.count(extras), 1);
        office.restored_whole();
    }
}
