//! Cards that the old payment company moved to the studio's own Stripe account, and members who have
//! to save theirs again.

use std::mem::swap;

use openmind_contract::people::{AddContact, ContactAddress};

use super::super::cards::Till;
use super::*;

const MOVED: &str = "Old Customer ID,New Customer ID\n101,cus_Flo1\n102,Gus Jay\n103,cus_Nobody\n";
const TWO_MEMBERS: &str = "Client ID,Membership,Price,Next Billing Date,Billing Cycle,Status\n\
     101,Unlimited,$155.00,1/20/2027,Monthly,Active\n102,Unlimited,$155.00,1/20/2027,Monthly,Active\n";

/// An import at a studio with a Stripe around the corner.
struct Both {
    till: Till,
    moving: Moving,
}

impl Both {
    fn begin() -> Self {
        let mut till = Till::connected();
        let mut office = Office::open();
        swap(&mut till.office, &mut office);
        let moving = Moving::begin_in(office, ImportSource::Mindbody);
        for (part, text) in [
            (ImportPart::People, PEOPLE),
            (ImportPart::Memberships, TWO_MEMBERS),
        ] {
            moving.brings(part, text);
        }
        moving.brings_cards(MOVED);
        moving.does(ImportWork::Read);
        moving.decides();
        moving.does(ImportWork::Apply);
        Self { till, moving }
    }

    /// What waits to be sent or asked outside.
    fn goes_out(&mut self) {
        swap(&mut self.till.office, &mut self.moving.office);
        self.till.works();
        swap(&mut self.till.office, &mut self.moving.office);
    }
}

impl Moving {
    /// The names of its columns are not always the same, so a person says what they are.
    fn brings_cards(&self, text: &str) {
        let file_id = self.sends(text);
        let layout = Layout {
            part: ImportPart::SavedCards,
            columns: [(Field::PersonId, 0), (Field::CardCustomer, 1)].into(),
            ..self.file(&file_id).likely.unwrap_or_else(|| Layout {
                part: ImportPart::SavedCards,
                columns: BTreeMap::new(),
                writing: openmind_core::import::read::likely_writing(&[]),
            })
        };
        let layout = Some(layout);
        let set = self.office.act(ANA, &SetImportFile { file_id, layout });
        assert!(set.is_ok(), "{set:?}");
    }
}

const CARDS: &str =
    "SELECT count(*) AS n FROM payment_methods WHERE state = 'usable' AND is_default = 1";
const KNOWN: &str = "SELECT count(*) AS n FROM payment_customers";

#[test]
fn a_moved_card_is_there_and_the_others_say_why_not() {
    let mut both = Both::begin();
    let view = both.moving.view();
    assert!(
        counted(&view).contains("SavedCards Same 1, SavedCards Problem 2"),
        "{view:?}"
    );
    let mut why = found(&both.moving.rows(ImportPart::SavedCards));
    why.sort();
    assert_eq!(
        why,
        [
            (TroubleKind::Unreadable, Field::CardCustomer),
            (TroubleKind::Unknown, Field::PersonId),
        ]
    );
    assert_eq!((view.cards.missing, both.moving.counts(CARDS)), (2, 0));
    both.till.stripe.saves_card("cus_Flo1");
    both.goes_out();
    assert_eq!(
        (both.moving.view().cards.missing, both.moving.counts(CARDS)),
        (1, 1)
    );
}

#[test]
fn who_has_no_card_is_asked_once_a_day_after_the_move() {
    let mut both = Both::begin();
    both.till.stripe.saves_card("cus_Flo1");
    // Nobody hears of it before the move.
    let refused = both.moving.runs(ImportWork::AskForCards);
    assert_eq!(code(refused), Some(ProblemCode::NotOpen));
    both.moving.moves("One card is missing.");
    both.goes_out();
    let before = both.till.mail.sent.borrow().len();
    assert!(both.moving.runs(ImportWork::AskForCards).is_ok());
    let again = both.moving.runs(ImportWork::AskForCards);
    assert_eq!(code(again), Some(ProblemCode::WrongMoment));
    assert!(both.moving.view().cards.asked_at.is_some());
    both.goes_out();
    let sent = both.till.mail.sent.borrow_mut().split_off(before);
    let [letter] = &sent[..] else {
        panic!("{sent:?}");
    };
    assert_eq!(letter.to.as_str(), "gus@example.com");
    assert!(
        letter.text.contains("https://studio.example/pay/card/stu_"),
        "{letter:?}"
    );
}

#[test]
fn an_undo_forgets_the_moved_cards() {
    let mut both = Both::begin();
    both.till.stripe.saves_card("cus_Flo1");
    both.goes_out();
    assert_eq!(
        (both.moving.counts(KNOWN), both.moving.counts(CARDS)),
        (1, 1)
    );
    assert!(both.moving.does_undo());
    assert_eq!(
        (both.moving.counts(KNOWN), both.moving.counts(CARDS)),
        (0, 0)
    );
}

#[test]
fn a_studio_without_an_account_has_nowhere_to_keep_cards() {
    let moving = Moving::begin();
    assert!(!moving.view().cards.taken);
    let file = moving.sends("Client ID,Stripe Customer ID\n101,cus_1\n");
    let layout = moving.file(&file).likely.unwrap();
    assert_eq!(layout.part, ImportPart::SavedCards);
    let refused = moving.sets(&file, Some(&layout));
    assert_eq!(code(refused), Some(ProblemCode::NoCards));
}

#[test]
fn a_moved_card_is_forgotten_when_two_records_are_joined() {
    let mut both = Both::begin();
    both.till.stripe.saves_card("cus_Flo1");
    both.goes_out();
    // Both are members of the same kind, so one of the two has to end first.
    let refused = both.moving.joins("Gus", "Flo");
    assert_eq!(code(refused), Some(ProblemCode::CannotJoin));
    let end = "UPDATE memberships SET state = 'ended' WHERE person_id =
        (SELECT person_id FROM people WHERE given_name = 'Flo')";
    both.moving.office.studio.script(end);
    let joined = both.moving.joins("Gus", "Flo");
    assert!(joined.is_ok(), "{joined:?}");
    let usable = "SELECT count(*) AS n FROM payment_methods WHERE state = 'usable'";
    let known = "SELECT count(*) AS n FROM payment_customers";
    let left = (both.moving.counts(usable), both.moving.counts(known));
    assert_eq!(left, (0, 0));
}

/// The card is the client's. Whoever else may get in by now does not find it there.
#[test]
fn a_moved_card_does_not_come_to_an_account_that_others_may_open() {
    let begins = |changes: &dyn Fn(&Moving)| {
        let till = Till::connected();
        let moving = Moving::begin_in(till.office, ImportSource::Mindbody);
        moving.brings(ImportPart::People, PEOPLE);
        moving.does(ImportWork::Read);
        moving.does(ImportWork::Apply);
        changes(&moving);
        moving.brings_cards("Client ID,Stripe Customer ID\n101,cus_1\n102,cus_2\n");
        moving.does(ImportWork::Read);
        moving.does(ImportWork::Apply);
        moving.counts(KNOWN)
    };
    assert_eq!(begins(&|_| ()), 2);
    // A phone number signs nobody in.
    let one_more_phone = |moving: &Moving| {
        let add = AddContact {
            person_id: moving.called("Flo"),
            address: ContactAddress::Phone {
                phone: "+13055550199".to_owned(),
            },
        };
        assert!(moving.office.act(ANA, &add).is_ok());
    };
    assert_eq!(begins(&one_more_phone), 2);
    let one_more_address = |moving: &Moving| {
        let add = AddContact {
            person_id: moving.called("Flo"),
            address: ContactAddress::Email {
                email: "new@example.com".to_owned(),
            },
        };
        assert!(moving.office.act(ANA, &add).is_ok());
    };
    assert_eq!(begins(&one_more_address), 1);
    assert_eq!(
        begins(&|moving| {
            let joined = moving.joins("Gus", "Flo");
            assert!(joined.is_ok(), "{joined:?}");
        }),
        0
    );
}
