//! A client brings a friend: who counts as one, and when the client gets the credit.

use openmind_contract::credit::{Credits, ListMyCredit};
use openmind_contract::discounts::CodeOff;
use openmind_contract::referrals::{
    MyReferral, MyReferrals, ReferralCode, ReferralResult, ReferralResults, SetReferralOffer,
    StartReferring,
};
use openmind_core::credit::CreditReason;

use super::*;
use crate::marketing::referrals::{GetMyReferrals, GetReferralResults};

/// Cy brings Bo. A friend gets 10% off, and Cy gets $20.
struct Friends {
    till: Till,
    code: String,
}

fn offer(version: u32) -> SetReferralOffer {
    SetReferralOffer {
        reward: cents(2_000),
        version,
        ..SetReferralOffer::example()
    }
}

impl Friends {
    fn open() -> Self {
        let till = Till::open();
        assert!(till.office.act(ANA, &offer(0)).is_ok());
        let code: ReferralCode = read(till.office.act(CY, &StartReferring {}));
        assert!(
            code.link
                .ends_with(&format!("/prices?discount={}", code.code))
        );
        let code = code.code;
        Self { till, code }
    }

    fn wants(&self, buyer: Option<u8>) -> StartSale {
        StartSale {
            buyer_id: buyer.map(id),
            discount: Some(SaleDiscount::Code {
                code: self.code.to_lowercase().into(),
            }),
            ..cart(vec![SaleLine {
                for_person_id: Some(id(BO)),
                ..line(&self.till.pack, 1)
            }])
        }
    }

    fn refused(&self, buyer: u8) -> Option<ProblemCode> {
        code(self.till.office.act(ANA, &self.wants(Some(buyer))))
    }

    /// Bo pays $90 and $9 tax.
    fn sells(&self) -> OrderInfo {
        let order = self.till.starts(&self.wants(Some(BO)));
        assert_eq!(order.total, cents(9_900));
        read(self.till.pays(&order.order_id, vec![cash(9_900)]))
    }

    /// Bo is in a class that begins in an hour.
    fn comes(&self) {
        self.till.office.studio.script(
            "INSERT INTO sessions (session_id, studio_id, service_id, starts_at, ends_at, local_on, local_time,
               capacity, state, place, version)
             SELECT 'ses_00000000010000000000000000', studio_id, 'svc_00000000010000000000000000',
               unixepoch('2027-01-05T15:00:00Z') * 1000, unixepoch('2027-01-05T16:00:00Z') * 1000,
               '2027-01-05', '10:00', 10, 'open', 'studio', 1 FROM studios LIMIT 1;
             INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode, state, source, created_at, version)
             VALUES ('bkg_00000000010000000000000000', 'ses_00000000010000000000000000', 'per_00000000020000000000000000', 'in_person', 'attended', 'client', 0, 1)",
        );
    }

    fn mine(&self) -> MyReferral {
        let seen: MyReferrals = read(self.till.office.look::<GetMyReferrals>(CY));
        seen.items.into_iter().next().unwrap()
    }

    /// Who has not come, who has, and the credit for them.
    fn brought(&self) -> (u32, u32, i64) {
        let mine = self.mine();
        let credit: Credits = read(self.till.office.look::<ListMyCredit>(CY));
        let left: i64 = credit.items.iter().map(|one| one.left.get()).sum();
        assert_eq!(left, mine.rewards.get());
        assert_eq!(
            self.till.holds("client_credit"),
            left.checked_neg().unwrap()
        );
        (mine.waiting, mine.rewarded, left)
    }

    fn result(&self) -> ReferralResult {
        let seen: ReferralResults = read(self.till.office.look::<GetReferralResults>(ANA));
        seen.items.into_iter().next().unwrap()
    }

    fn days_go_by(&mut self, days: u32) {
        for _ in 0..days {
            self.till.office.passes_a_day();
            self.till.office.run_jobs();
        }
    }
}

#[test]
fn the_client_gets_credit_a_day_after_the_friend_came() {
    let mut friends = Friends::open();
    friends.sells();
    assert_eq!(friends.brought(), (1, 0, 0));
    friends.comes();
    // The visit ended 22 hours ago.
    friends.days_go_by(1);
    assert_eq!(friends.brought(), (1, 0, 0));
    friends.days_go_by(1);
    assert_eq!(friends.brought(), (0, 1, 2_000));
    let credit: Credits = read(friends.till.office.look::<ListMyCredit>(CY));
    assert_eq!(credit.items[0].moves[0].reason, CreditReason::Referral);
    friends.days_go_by(2);
    assert_eq!(friends.brought(), (0, 1, 2_000));
    let result = friends.result();
    assert_eq!((result.friends, result.rewarded), (1, 1));
    let amounts = [result.income, result.given, result.rewards].map(Cents::get);
    assert_eq!(amounts, [9_000, 1_000, 2_000]);
}

#[test]
fn a_reward_stays_when_money_goes_back_later_and_none_is_given_when_it_went_before() {
    let mut friends = Friends::open();
    let order = friends.sells();
    friends.comes();
    friends.days_go_by(2);
    friends.till.refunds(&back(&order, 0, 9_900));
    friends.days_go_by(1);
    assert_eq!(friends.brought(), (0, 1, 2_000));
    assert_eq!(friends.result().friends, 0);

    let mut friends = Friends::open();
    let order = friends.sells();
    friends.till.refunds(&back(&order, 0, 9_900));
    friends.comes();
    friends.days_go_by(3);
    assert_eq!(friends.brought(), (0, 0, 0));
}

#[test]
fn only_someone_new_is_a_friend() {
    let friends = Friends::open();
    // Cy cannot bring Cy, and Ana must know who buys.
    assert_eq!(friends.refused(CY), Some(ProblemCode::OnlyNewClients));
    let nobody = friends.till.office.act(ANA, &friends.wants(None));
    let missing = ("buyer_id".to_owned(), FieldCode::Missing);
    assert_eq!(wrong(nobody), [missing]);
    // Who is paying cannot begin once more, but after giving up they can.
    let first = friends.till.starts(&friends.wants(Some(BO)));
    assert_eq!(friends.refused(BO), Some(ProblemCode::DiscountUsed));
    let order_id = first.order_id;
    assert!(friends.till.office.act(ANA, &DropSale { order_id }).is_ok());
    friends.sells();
    assert_eq!(friends.refused(BO), Some(ProblemCode::OnlyNewClients));
}

#[test]
fn a_family_brings_nobody_of_its_own() {
    for script in [
        "INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay) VALUES
           ('per_00000000030000000000000000', 'per_00000000020000000000000000', 1, 1)",
        "INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay) VALUES
           ('per_00000000020000000000000000', 'per_00000000030000000000000000', 1, 1)",
        "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
         VALUES ('cnt_00000000020000000000000000', 'per_00000000020000000000000000', 'email', 'us@example.com', 1),
           ('cnt_00000000030000000000000000', 'per_00000000030000000000000000', 'email', 'us@example.com', 1)",
    ] {
        let friends = Friends::open();
        friends.till.office.studio.script(script);
        assert_eq!(friends.refused(BO), Some(ProblemCode::OnlyNewClients), "{script}");
    }
}

#[test]
fn parents_of_one_child_bring_nobody_of_each_other() {
    let friends = Friends::open();
    friends.till.office.studio.script(
        "INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at, version)
         VALUES ('per_00000000080000000000000000', 'Kit', 'Lee', 'active', 0, 0, 1);
         INSERT INTO guardianships (guardian_id, dependent_id, can_book, can_pay) VALUES
           ('per_00000000030000000000000000', 'per_00000000080000000000000000', 1, 1),
           ('per_00000000020000000000000000', 'per_00000000080000000000000000', 1, 1)",
    );
    assert_eq!(friends.refused(BO), Some(ProblemCode::OnlyNewClients));
}

#[test]
fn nobody_brings_themselves_by_having_someone_new_pay() {
    let friends = Friends::open();
    let mut wanted = friends.wants(Some(BO));
    wanted.lines[0].for_person_id = Some(id(CY));
    assert_eq!(
        code(friends.till.office.act(ANA, &wanted)),
        Some(ProblemCode::OnlyNewClients)
    );
    // Someone who has been here is no friend either, whoever pays.
    let other = StartSale {
        buyer_id: Some(id(ANA)),
        ..cart(vec![SaleLine {
            for_person_id: Some(id(ANA)),
            ..line(&friends.till.pack, 1)
        }])
    };
    let order = friends.till.starts(&other);
    let paid = friends
        .till
        .pays(&order.order_id, vec![cash(order.total.get())]);
    assert!(paid.is_ok());
    wanted.lines[0].for_person_id = Some(id(ANA));
    assert_eq!(
        code(friends.till.office.act(ANA, &wanted)),
        Some(ProblemCode::OnlyNewClients)
    );
}

#[test]
fn the_first_sale_is_still_the_first_when_it_is_paid() {
    let friends = Friends::open();
    let with_code = friends.till.starts(&friends.wants(Some(BO)));
    let full = StartSale {
        discount: None,
        ..friends.wants(Some(BO))
    };
    let full = friends.till.starts(&full);
    let paid = friends
        .till
        .pays(&full.order_id, vec![cash(full.total.get())]);
    assert!(paid.is_ok());
    let late = friends.till.pays(&with_code.order_id, vec![cash(9_900)]);
    assert_eq!(code(late), Some(ProblemCode::ChangedMeanwhile));
}

#[test]
fn a_code_that_takes_nothing_off_is_kept_for_another_sale() {
    let friends = Friends::open();
    friends
        .till
        .office
        .studio
        .script("UPDATE prices SET amount_cents = 0");
    assert_eq!(friends.refused(BO), Some(ProblemCode::CodeGivesNothing));
    friends
        .till
        .office
        .studio
        .script("UPDATE prices SET amount_cents = 10000");
    friends.sells();
}

#[test]
fn an_archived_client_waits_and_brings_nobody() {
    let mut friends = Friends::open();
    let order = friends.sells();
    friends.comes();
    friends.till.office.studio.script(
        "UPDATE people SET state = 'archived' WHERE person_id = 'per_00000000030000000000000000'",
    );
    friends.days_go_by(3);
    assert_eq!(friends.refused(ANA), Some(ProblemCode::DiscountOver));
    friends.till.office.studio.script(
        "UPDATE people SET state = 'active' WHERE person_id = 'per_00000000030000000000000000'",
    );
    assert_eq!(friends.brought(), (1, 0, 0));
    friends.days_go_by(1);
    assert_eq!(friends.brought(), (0, 1, 2_000));
    // Staff can find out for whom the credit was, and Bo is not told.
    let asked = format!("order_id={}", order.order_id);
    let seen: OrderInfo = read(friends.till.office.ask::<GetOrder>(ANA, pairs(&asked)));
    assert_eq!(seen.brought_by.map(|by| by.person_id), Some(id(CY)));
    let own: Orders = read(friends.till.office.look::<ListMyOrders>(BO));
    assert_eq!(own.items[0].brought_by, None);
}

#[test]
fn an_offer_that_is_off_keeps_what_was_promised() {
    let mut friends = Friends::open();
    friends.sells();
    let off = SetReferralOffer {
        is_on: false,
        reward: cents(500),
        ..offer(1)
    };
    let act = |offer: &SetReferralOffer| friends.till.office.act(ANA, offer);
    // The one who has an old page does not write over it.
    assert_eq!(code(act(&offer(0))), Some(ProblemCode::ChangedMeanwhile));
    assert_eq!(code(act(&offer(7))), Some(ProblemCode::ChangedMeanwhile));
    assert!(act(&off).is_ok());
    let new = StartSale {
        buyer_id: Some(id(ANA)),
        ..friends.wants(None)
    };
    assert_eq!(
        code(friends.till.office.act(ANA, &new)),
        Some(ProblemCode::DiscountOver)
    );
    assert_eq!(friends.mine().offer, None);
    friends.comes();
    friends.days_go_by(2);
    assert_eq!(friends.brought(), (0, 1, 2_000));
}

#[test]
fn an_offer_gives_both_sides_something() {
    let till = Till::open();
    let nothing = SetReferralOffer {
        off: CodeOff::Amount {
            amount: Cents::ZERO,
        },
        reward: Cents::ZERO,
        ..offer(0)
    };
    let fields = wrong(till.office.act(ANA, &nothing)).into_iter();
    assert_eq!(
        fields.map(|(field, _)| field).collect::<Vec<_>>(),
        ["off", "reward"]
    );
    let elsewhere = SetReferralOffer {
        merchant_id: id(9),
        ..offer(0)
    };
    assert_eq!(
        code(till.office.act(ANA, &elsewhere)),
        Some(ProblemCode::NotFound)
    );
    assert_eq!(
        code(till.office.act(CY, &offer(0))),
        Some(ProblemCode::NotAllowed)
    );
}

#[test]
fn a_client_keeps_their_code() {
    let friends = Friends::open();
    let again: ReferralCode = read(friends.till.office.act(CY, &StartReferring {}));
    assert_eq!(again.code, friends.code);
    let seen: MyReferrals = read(friends.till.office.look::<GetMyReferrals>(BO));
    assert_eq!(seen.code, None);
    assert_eq!(
        seen.items[0].offer.map(|offer| offer.reward),
        Some(cents(2_000))
    );
}
