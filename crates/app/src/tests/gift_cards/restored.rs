//! After a restore, a gift card that was used or paid back is still over.

use openmind_core::order::AfterRefund;

use super::*;

impl Desk {
    fn goes_back_to(&self, copy: &super::super::restore::Copy) {
        self.office.studio.put_back(copy, self.office.now);
        self.office.books_agree();
    }
}

#[test]
fn a_card_that_was_used_is_not_used_again() {
    let desk = Desk::open(Lasts::Forever);
    let order = desk.sells(Some(BO), (1, 5_000));
    let code = desk.office.shows_code(BO, &card(&order, 0));
    let copy = desk.office.studio.copy(desk.office.now);
    assert!(desk.brings(CY, code.clone()).is_ok());
    desk.goes_back_to(&copy);
    desk.office.restored_whole();
    assert_eq!(
        super::code(desk.brings(BO, code)),
        Some(ProblemCode::GiftCardOver)
    );
    assert_eq!(desk.office.credit(BO).len(), 0);
    assert_eq!(desk.office.credit_left(CY), 5_000);
}

#[test]
fn a_card_that_was_paid_back_or_ran_out_is_over() {
    let mut desk = Desk::open(Lasts::Forever);
    let order = desk.sells(Some(BO), (1, 5_000));
    let other = desk.sells(Some(BO), (1, 5_000));
    desk.office.studio.script(
        format!(
            "UPDATE gift_cards SET last_day = '2027-01-06' WHERE order_line_id = '{}';",
            other.lines[0].order_line_id
        )
        .leak(),
    );
    let copy = desk.office.studio.copy(desk.office.now);
    let refund = RefundOrder {
        after: AfterRefund::Ends,
        ..back(&order, 0, 5_000)
    };
    assert!(desk.office.act(ANA, &refund).is_ok());
    desk.comes_to("2027-01-09T14:00:00Z");
    desk.goes_back_to(&copy);
    assert_eq!(desk.state(&order), GiftCardState::Void);
    assert_eq!(desk.state(&other), GiftCardState::Expired);
    let (owed, income) = (
        desk.holds("gift_card_liability"),
        desk.holds("breakage_income"),
    );
    assert_eq!((owed, income), (0, -5_000));
}

/// The copy does not have the card, and Cy still has the credit that came of it.
#[test]
fn credit_of_a_card_that_was_sold_since_stays() {
    let desk = Desk::open(Lasts::Forever);
    let copy = desk.office.studio.copy(desk.office.now);
    let order = desk.sells(Some(BO), (1, 5_000));
    let code = desk.office.shows_code(BO, &card(&order, 0));
    assert!(desk.brings(CY, code).is_ok());
    for _ in 0..2 {
        desk.goes_back_to(&copy);
        assert_eq!(desk.office.credit_left(CY), 5_000);
    }
}

/// The card is over, and nobody in the copy has its credit. The books say so too.
#[test]
fn a_card_that_someone_new_used_is_over() {
    let desk = Desk::open(Lasts::Forever);
    let order = desk.sells(Some(BO), (1, 5_000));
    let gift = desk.office.shows_code(BO, &card(&order, 0));
    let copy = desk.office.studio.copy(desk.office.now);
    desk.office.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         VALUES ('per_00000000090000000000000000', 'New', 'One', 'active', 0, 0);",
    );
    let used = UseGiftCardForClient {
        studio_id: id(1),
        person_id: id(9),
        code: gift.code.clone(),
    };
    assert!(desk.office.act(ANA, &used).is_ok());
    desk.goes_back_to(&copy);
    assert_eq!(
        super::code(desk.brings(CY, gift)),
        Some(ProblemCode::GiftCardOver)
    );
    let (owed, income) = (desk.holds("client_credit"), desk.holds("breakage_income"));
    assert_eq!((owed, income), (0, -5_000));
}
