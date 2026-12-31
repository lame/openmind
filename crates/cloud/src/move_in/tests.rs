use std::cell::{Cell, RefCell};

use futures_util::FutureExt;
use jiff::{SignedDuration, Timestamp};
use openmind_core::moving::NewState;

use super::*;
use crate::book::{BookFault, WaitingOperation};
use crate::fake::{Platform, move_standing, offline_key};
use crate::operation::Release;
use crate::run::{Door, HostFault};

const NOW: Timestamp = Timestamp::UNIX_EPOCH;
const OLD: &str = "https://old.example.com";

fn root() -> RootKey {
    RootKey::read(&URL_SAFE_NO_PAD.encode([5_u8; 32])).unwrap()
}

fn instance() -> Instance {
    Instance {
        script: "harbour-yoga".to_owned(),
        bucket: "instance-harbour-yoga".to_owned(),
        hostname: "harbour-yoga.example.com".to_owned(),
        release: Some(Release::parse("1.0.0").unwrap()),
        door: Door::Closed,
        number: 1,
    }
}

fn empty_platform(for_instance: &Instance) -> Platform {
    let platform = Platform::default();
    platform
        .buckets
        .borrow_mut()
        .insert(for_instance.bucket.clone());
    platform.scripts.borrow_mut().insert(
        for_instance.script.clone(),
        Release::parse("1.0.0").unwrap(),
    );
    platform.hostnames.borrow_mut().insert(
        for_instance.hostname.clone(),
        (for_instance.script.clone(), Door::Closed),
    );
    platform.is_set_up.set(false);
    platform
}

#[derive(Default)]
struct FakeBook {
    waiting: RefCell<Option<WaitingOperation>>,
    saved: RefCell<Vec<(SealedKey, Timestamp)>>,
    refuse_save: Cell<bool>,
    go_calls: Cell<u32>,
}

#[async_trait(?Send)]
impl TicketBook for FakeBook {
    async fn waiting_at_ticket(
        &self,
        _instance_id: &str,
    ) -> Result<Option<WaitingOperation>, BookFault> {
        Ok(self.waiting.borrow().clone())
    }

    async fn keep_sealed(
        &self,
        _operation_id: &str,
        _revision: i64,
        copy: &SealedKey,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        if self.refuse_save.get() {
            return Err(BookFault::NotThere);
        }
        self.saved.borrow_mut().push((copy.clone(), now));
        Ok(())
    }

    async fn is_key_on_its_way(
        &self,
        _operation_id: &str,
        _revision: i64,
        now: Timestamp,
    ) -> Result<bool, BookFault> {
        let saved = self.saved.borrow();
        let newest = saved.iter().map(|(_, at)| *at).max();
        Ok(newest.is_some_and(|at| now.duration_since(at) < SignedDuration::from_mins(2)))
    }

    async fn go_on(
        &self,
        operation_id: &str,
        revision: i64,
        _now: Timestamp,
    ) -> Result<(), BookFault> {
        let matches = self.waiting.borrow().as_ref().is_some_and(|waiting| {
            waiting.operation_id == operation_id && waiting.revision == revision
        });
        if !matches {
            return Err(BookFault::NotThere);
        }
        self.waiting.replace(None);
        self.go_calls.set(self.go_calls.get().saturating_add(1));
        Ok(())
    }
}

struct Seq(Cell<u8>);

impl Entropy for Seq {
    fn fill(&self, into: &mut [u8]) {
        let next = self.0.get().wrapping_add(1);
        self.0.set(next);
        into.fill(next);
    }
}

struct OldCall {
    from: String,
    origin: String,
    claim_hash: String,
}

struct Fixture {
    instance: Instance,
    platform: Platform,
    book: FakeBook,
    answer: RefCell<TakeAnswer>,
    taken: MoveTaken,
    old_calls: RefCell<Vec<OldCall>>,
    ticket: Secret,
    root_text: Secret,
    now: Cell<Timestamp>,
    entropy: Seq,
    sealing: SealingKey,
}

impl Fixture {
    fn new_taking(from: &str) -> Self {
        let root = root();
        let ticket = MoveTicket::new_random([9_u8; 32], from.to_owned());
        let sealed = ticket.seal_root(&root, [9_u8; 12]);
        let taken = MoveTaken {
            sealed_root: sealed,
            root_key_name: root.name(),
        };
        let ticket_text = Secret::new(ticket.text().reveal().to_owned());
        let instance = instance();
        let platform = empty_platform(&instance);
        let book = FakeBook::default();
        book.waiting.replace(Some(WaitingOperation {
            operation_id: "opr_1".to_owned(),
            revision: 1,
        }));
        Self {
            instance,
            platform,
            book,
            answer: RefCell::new(TakeAnswer::Taken(taken.clone())),
            taken,
            old_calls: RefCell::new(Vec::new()),
            ticket: ticket_text,
            root_text: root.text(),
            now: Cell::new(NOW),
            entropy: Seq(Cell::new(0)),
            sealing: offline_key().sealing_key(),
        }
    }

    fn give(&self) -> FlowOutcome {
        let ask = TicketAsk {
            instance: &self.instance,
            instance_id: "ins_1",
            ticket: &self.ticket,
            now: self.now.get(),
        };
        let ports = TicketPorts {
            host: &self.platform,
            old_sides: self,
            book: &self.book,
            entropy: &self.entropy,
            sealing: &self.sealing,
        };
        give_ticket(ports, &ask).now_or_never().unwrap()
    }

    fn land_root(&self) {
        self.platform
            .secrets
            .borrow_mut()
            .entry(self.instance.script.clone())
            .or_default()
            .insert("ROOT_SECRET".to_owned(), self.root_text.reveal().to_owned());
    }
}

#[async_trait(?Send)]
impl OldSides for Fixture {
    async fn take(&self, from: &str, take: &MoveTake) -> TakeAnswer {
        self.old_calls.borrow_mut().push(OldCall {
            from: from.to_owned(),
            origin: take.origin.clone(),
            claim_hash: take.claim_hash.clone(),
        });
        self.answer.borrow().clone()
    }
}

#[test]
fn a_ticket_takes_the_root_key_once_after_its_sealed_copy_is_saved() {
    let fixture = Fixture::new_taking(OLD);
    *fixture.platform.move_standing.borrow_mut() =
        Some(move_standing(OLD, NewState::Ready, None, false));
    assert_eq!(fixture.give(), FlowOutcome::KeyOnItsWay);
    assert_eq!(fixture.platform.roots_given.get(), 1);
    assert_eq!(fixture.platform.root_attempts.get(), 1);
    assert_eq!(fixture.book.saved.borrow().len(), 1);
    let copy = fixture.book.saved.borrow()[0].0.clone();
    let opened = offline_key()
        .open(&fixture.instance.script, &copy.sealed)
        .unwrap();
    assert_eq!(opened.text().reveal(), fixture.root_text.reveal());
}

#[test]
fn the_same_ticket_then_begins_the_move_with_a_fresh_claim() {
    let fixture = Fixture::new_taking(OLD);
    *fixture.platform.move_standing.borrow_mut() =
        Some(move_standing(OLD, NewState::Ready, None, false));
    assert_eq!(fixture.give(), FlowOutcome::KeyOnItsWay);
    assert_eq!(fixture.give(), FlowOutcome::Begun);
    assert_eq!(fixture.platform.roots_given.get(), 1);
    assert_eq!(fixture.book.go_calls.get(), 1);
    let calls = fixture.old_calls.borrow();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].from, OLD);
    assert_eq!(calls[0].origin, "https://harbour-yoga.example.com");
    assert_eq!(calls[1].origin, calls[0].origin);
    assert_ne!(calls[1].claim_hash, calls[0].claim_hash);
}

#[test]
fn a_bad_ticket_or_one_from_its_own_address_is_refused() {
    let mut fixture = Fixture::new_taking(OLD);
    fixture.ticket = Secret::new("not a ticket".to_owned());
    assert_eq!(fixture.give(), FlowOutcome::Refused(Refusal::TicketNotGood));
    let fixture = Fixture::new_taking("https://harbour-yoga.example.com");
    assert_eq!(fixture.give(), FlowOutcome::Refused(Refusal::TicketNotGood));
    assert!(fixture.old_calls.borrow().is_empty());
}

#[test]
fn a_ticket_needs_the_operation_to_wait_and_the_instance_to_be_empty() {
    let fixture = Fixture::new_taking(OLD);
    fixture.book.waiting.replace(None);
    assert_eq!(fixture.give(), FlowOutcome::Refused(Refusal::NotWaiting));
    let fixture = Fixture::new_taking(OLD);
    fixture.platform.is_set_up.set(true);
    assert_eq!(fixture.give(), FlowOutcome::Refused(Refusal::NotEmpty));
    assert!(fixture.old_calls.borrow().is_empty());
    assert!(
        fixture
            .platform
            .secrets
            .borrow()
            .get("harbour-yoga")
            .is_none()
    );
}

#[test]
fn every_refusal_of_the_old_side_keeps_its_known_word() {
    let cases = [
        (
            TakeAnswer::Refused {
                status: 404,
                reason: None,
            },
            Refusal::TicketUnknown,
        ),
        (
            TakeAnswer::Refused {
                status: 409,
                reason: Some("taken".to_owned()),
            },
            Refusal::Taken,
        ),
        (
            TakeAnswer::Refused {
                status: 409,
                reason: Some("over".to_owned()),
            },
            Refusal::Over,
        ),
        (
            TakeAnswer::Refused {
                status: 409,
                reason: Some("moved".to_owned()),
            },
            Refusal::Moved,
        ),
        (
            TakeAnswer::Refused {
                status: 409,
                reason: Some("outside text".to_owned()),
            },
            Refusal::Refused,
        ),
    ];
    for (answer, wanted) in cases {
        let fixture = Fixture::new_taking(OLD);
        fixture.answer.replace(answer);
        assert_eq!(fixture.give(), FlowOutcome::Refused(wanted));
        assert_eq!(fixture.book.saved.borrow().len(), 0);
        assert_eq!(fixture.platform.root_attempts.get(), 0);
    }
}

#[test]
fn a_lost_take_changes_nothing_and_the_same_ticket_works_again() {
    let fixture = Fixture::new_taking(OLD);
    fixture.answer.replace(TakeAnswer::NoAnswer);
    assert_eq!(fixture.give(), FlowOutcome::Unavailable);
    assert!(fixture.book.saved.borrow().is_empty());
    assert_eq!(fixture.platform.root_attempts.get(), 0);
    fixture
        .answer
        .replace(TakeAnswer::Taken(fixture.taken.clone()));
    assert_eq!(fixture.give(), FlowOutcome::KeyOnItsWay);
    assert_eq!(fixture.old_calls.borrow().len(), 2);
    assert_eq!(fixture.old_calls.borrow()[0].claim_hash.len(), 43);
    assert_eq!(fixture.platform.roots_given.get(), 1);
}

#[test]
fn a_sealed_copy_that_cannot_be_saved_gives_nothing() {
    let fixture = Fixture::new_taking(OLD);
    fixture.book.refuse_save.set(true);
    assert_eq!(fixture.give(), FlowOutcome::Unavailable);
    assert_eq!(fixture.platform.root_attempts.get(), 0);
    assert_eq!(fixture.platform.roots_given.get(), 0);
    assert!(fixture.book.saved.borrow().is_empty());
}

#[test]
fn a_root_key_with_another_name_is_refused_and_nothing_is_saved() {
    let fixture = Fixture::new_taking(OLD);
    let mut wrong = fixture.taken.clone();
    wrong.root_key_name = "another-name".to_owned();
    fixture.answer.replace(TakeAnswer::Taken(wrong));
    assert_eq!(fixture.give(), FlowOutcome::Refused(Refusal::WrongRootKey));
    assert!(fixture.book.saved.borrow().is_empty());
    assert_eq!(fixture.platform.root_attempts.get(), 0);
}

#[test]
fn a_ticket_of_another_company_does_not_replace_the_key_that_is_there() {
    let fixture = Fixture::new_taking(OLD);
    let other_root = RootKey::read(&URL_SAFE_NO_PAD.encode([6_u8; 32])).unwrap();
    fixture
        .platform
        .secrets
        .borrow_mut()
        .entry(fixture.instance.script.clone())
        .or_default()
        .insert(
            "ROOT_SECRET".to_owned(),
            other_root.text().reveal().to_owned(),
        );
    assert_eq!(fixture.give(), FlowOutcome::Refused(Refusal::WrongRootKey));
    assert!(fixture.book.saved.borrow().is_empty());
    assert_eq!(fixture.platform.root_attempts.get(), 0);
}

#[test]
fn a_key_that_is_on_its_way_is_not_put_a_second_time() {
    let fixture = Fixture::new_taking(OLD);
    fixture.platform.hold_roots.set(true);
    assert_eq!(fixture.give(), FlowOutcome::KeyOnItsWay);
    assert_eq!(fixture.platform.root_attempts.get(), 1);
    assert_eq!(fixture.give(), FlowOutcome::KeyOnItsWay);
    assert_eq!(fixture.platform.root_attempts.get(), 1);
    fixture
        .now
        .set(NOW.checked_add(SignedDuration::from_mins(3)).unwrap());
    assert_eq!(fixture.give(), FlowOutcome::KeyOnItsWay);
    assert_eq!(fixture.platform.root_attempts.get(), 2);
}

#[test]
fn a_lost_begin_keeps_the_sealed_copy_and_the_same_ticket_begins_again() {
    let fixture = Fixture::new_taking(OLD);
    fixture.land_root();
    fixture
        .platform
        .move_answers
        .borrow_mut()
        .push_back(Err(HostFault::Later));
    assert_eq!(fixture.give(), FlowOutcome::Unavailable);
    assert_eq!(fixture.book.saved.borrow().len(), 1);
    assert_eq!(fixture.platform.roots_given.get(), 0);
    *fixture.platform.move_standing.borrow_mut() =
        Some(move_standing(OLD, NewState::Ready, None, false));
    assert_eq!(fixture.give(), FlowOutcome::Begun);
    assert_eq!(fixture.book.saved.borrow().len(), 2);
    assert_eq!(fixture.book.go_calls.get(), 1);
    assert_eq!(fixture.old_calls.borrow().len(), 2);
    assert_eq!(
        fixture.old_calls.borrow()[0].origin,
        fixture.old_calls.borrow()[1].origin
    );
}

#[test]
fn a_begin_refusal_keeps_its_known_word() {
    let fixture = Fixture::new_taking(OLD);
    fixture.land_root();
    fixture
        .platform
        .move_answers
        .borrow_mut()
        .push_back(Ok(MoveAnswer::Refused {
            code: "wrong_moment".to_owned(),
            reason: "wrong_email".to_owned(),
        }));
    assert_eq!(fixture.give(), FlowOutcome::Refused(Refusal::WrongEmail));
    assert_eq!(fixture.book.go_calls.get(), 0);
}

#[test]
fn an_instance_that_is_already_the_new_side_only_goes_on_to_look() {
    let fixture = Fixture::new_taking(OLD);
    *fixture.platform.moving.borrow_mut() = Some(crate::run::Moving {
        side: MovingSide::New,
        state: "going".to_owned(),
        to: Some(OLD.to_owned()),
        may_be_deleted: false,
    });
    assert_eq!(fixture.give(), FlowOutcome::Begun);
    assert!(fixture.old_calls.borrow().is_empty());
    assert!(fixture.book.saved.borrow().is_empty());
    assert_eq!(fixture.platform.root_attempts.get(), 0);
    assert_eq!(fixture.book.go_calls.get(), 1);
}

#[test]
fn silence_from_the_instance_is_unavailable_and_touches_nothing() {
    let fixture = Fixture::new_taking(OLD);
    fixture
        .platform
        .probe_fails
        .borrow_mut()
        .insert("harbour-yoga".to_owned());
    assert_eq!(fixture.give(), FlowOutcome::Unavailable);
    assert!(fixture.old_calls.borrow().is_empty());
    assert!(fixture.book.saved.borrow().is_empty());
}

#[test]
fn the_answer_of_a_kind_is_checked_against_the_known_words() {
    assert_eq!(
        Refusal::from_instance_answer("wrong_code", ""),
        Refusal::WrongCode
    );
    assert_eq!(
        Refusal::from_instance_answer("code_over", ""),
        Refusal::CodeOver
    );
    assert_eq!(
        Refusal::from_instance_answer("wrong_moment", "gave_over"),
        Refusal::GaveOver
    );
    assert_eq!(
        Refusal::from_instance_answer("wrong_moment", "outside text"),
        Refusal::Refused
    );
}
