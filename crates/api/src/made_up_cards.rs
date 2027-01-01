//! The provider of cards of a try-out studio. It is made up, and the studio's own database keeps what
//! it knows, so a payment is still there when the platform moves the studio elsewhere.

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

use async_trait::async_trait;
use openmind_contract::try_out::MadeUpCard;
use openmind_made_up::stripe::{
    CAREFUL_BANK, EMPTY_CARD, FakeStripe, Fields, GOOD_CARD, LATE_CARD, TypedIn,
};
use openmind_platform::ambient::WorkerClock;
use openmind_ports::database::DbFault;
use openmind_ports::http::{Answer, Http, Limits, NoAnswer, Request};
use openmind_ports::repos::{Ending, Store as _};
use openmind_store::repos::SqlStore;
use worker::State;

use crate::records::{Db, Records};

/// So many payments, refunds and lines of the balance fit well into one value of the database.
const MOST: usize = 500;

/// What the box types for the card whose payment goes well, but whose answer gets lost.
const LATE: &str = "ctoken_late";

#[derive(Debug)]
pub struct MadeUpCards {
    stripe: FakeStripe,
    store: Records,
    /// What the database has.
    kept: RefCell<Option<String>>,
}

impl MadeUpCards {
    /// The database has the shape of this release by now.
    pub fn of(state: &State) -> Result<Self, DbFault> {
        let store = SqlStore(Db::of(state));
        let stripe = FakeStripe::new(Rc::new(WorkerClock), []).with_someone();
        let mut known = None;
        store.look(&mut |repos| {
            known = repos.try_out().cards()?;
            Ok(())
        })?;
        let fits = known.as_deref().is_none_or(|known| stripe.recall(known));
        let column = "known_json";
        let kept = RefCell::new(known);
        fits.then_some(Self {
            stripe,
            store,
            kept,
        })
        .ok_or(DbFault::Corrupt { column })
    }

    fn keep(&self) -> Result<(), DbFault> {
        self.stripe.forgets_old(MOST);
        let known = self.stripe.known().ok_or(DbFault::TooLarge)?;
        if self.kept.borrow().as_ref() == Some(&known) {
            return Ok(());
        }
        self.store.change(&mut |repos| {
            repos.try_out().keep_cards(&known)?;
            Ok(Ending::Keep)
        })?;
        self.kept.replace(Some(known));
        Ok(())
    }

    /// The person answers their bank. The secret is the one that the box got.
    pub fn bank_checks(&self, secret: &str, is_good: bool) -> Result<(), DbFault> {
        let payment = secret.strip_suffix("_secret").unwrap_or(secret);
        self.stripe.bank_checks(payment, is_good);
        self.keep()
    }

    /// Someone typed one of the made-up cards into the form of our own pages.
    pub fn types_in(&self, secret: &str, card: MadeUpCard) -> Result<TypedIn, DbFault> {
        let card = match card {
            MadeUpCard::Good => GOOD_CARD,
            MadeUpCard::Empty => EMPTY_CARD,
            MadeUpCard::Careful => CAREFUL_BANK,
            MadeUpCard::Late => LATE_CARD,
        };
        let typed = self.stripe.types_in(secret, card);
        self.keep()?;
        Ok(typed)
    }

    fn hears(&self, request: &Request) -> Result<Answer, NoAnswer> {
        let answer = self.stripe.hears(request);
        if let Err(fault) = self.keep() {
            worker::console_error!("made-up cards: {fault}");
            return Err(NoAnswer::ConnectionLost);
        }
        if is_late(request) {
            return Err(NoAnswer::ConnectionLost);
        }
        answer
    }
}

/// The cards of a try-out studio, which are there once its database is open.
#[derive(Debug, Default)]
pub struct NowOrLater(OnceCell<MadeUpCards>);

impl NowOrLater {
    pub fn get(&self) -> Option<&MadeUpCards> {
        self.0.get()
    }

    pub fn come(&self, cards: MadeUpCards) {
        self.0.set(cards).ok();
    }
}

#[async_trait(?Send)]
impl Http for NowOrLater {
    async fn send(&self, request: &Request, _: Limits) -> Result<Answer, NoAnswer> {
        match self.get() {
            Some(cards) => cards.hears(request),
            None => Err(NoAnswer::ConnectionLost),
        }
    }
}

fn is_late(request: &Request) -> bool {
    let body = request.body.as_ref();
    let form = body.and_then(|body| Fields::read(std::str::from_utf8(&body.bytes).ok()?));
    form.is_some_and(|form| form.get("confirmation_token").as_deref() == Some(LATE))
}
