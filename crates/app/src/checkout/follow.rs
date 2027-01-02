//! Asks the provider about a payment until it is over, whoever else tells us of it.

use std::rc::Rc;

use jiff::{SignedDuration, Timestamp};
use openmind_core::access::{Actor, OwnWork};
use openmind_core::card_account::AccountState;
use openmind_core::connection::Connection;
use openmind_core::id::{Id, Merchant, Payment, PaymentMethod};
use openmind_core::money::Money;
use openmind_core::order::OrderState;
use openmind_core::payment::{
    Move, PaymentEvent, PaymentFailure, PaymentState, Shown, Times, ask_again, next_move,
};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::payments::{
    CardHere, OnReader, PayHow, PaymentAsk, PaymentSeen, Payments, ProviderCustomer,
    ProviderMethod, ProviderPayment, ProviderReader, WaitsFor,
};
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::connections::AccountRow;
use openmind_ports::repos::orders::OrderRow;
use openmind_ports::repos::payment_box::{BoxCard, InBox};
use openmind_ports::repos::saved_cards::Payer;
use openmind_ports::repos::{DomainEvent, Ending, Repos, Store};
use openmind_ports::service::{FaultKind, ServiceFault, Written};

use super::give_back::give_all_back;
use super::settle::{cannot_give, ends, happens, hear, is_untried, kept_for, note_sent_back, stop};
use crate::action::{Ask, Stop};
use crate::card_accounts::{account_of, open};
use crate::effects::Outside;
use crate::outages;
use crate::sales::HOLDS;
use crate::saved_cards::customer;

/// How long someone at the payment box or a reader waits until a card is asked for. Then they are told
/// that nothing was taken, rather than be charged when they no longer expect it.
const WAITS_FOR: SignedDuration = SignedDuration::from_mins(2);
/// How often a payment at a reader is looked at, and for how long so often.
const SOON: SignedDuration = SignedDuration::from_secs(15);
const SOON_FOR: SignedDuration = SignedDuration::from_mins(45);
const GIVE_UP: SignedDuration = SignedDuration::from_hours(14 * 24);

/// Plans a question to the provider. The lane is what it is about.
pub fn plan(
    effect: Effect,
    (once_key, lane): (String, String),
    at: Timestamp,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(), DbFault> {
    let effect = NewEffect {
        id: ask.new_id()?,
        effect,
        once_key,
        lane,
        // What was begun is brought to its end, whatever becomes of the studio.
        merchant: None,
        run_after: at,
        give_up_at: after(at, GIVE_UP),
    };
    repos.effects().add(&effect, ask.now)
}

fn follow(
    row: &CardPaymentRow,
    asked: u32,
    at: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let effect = Effect::FollowPayment {
        payment: row.id.clone(),
        asked: Some(asked),
    };
    let once = format!("follow:{}:{asked}", row.id);
    let lane = format!("payment:{}", row.id);
    plan(effect, (once, lane), at, (repos, ask))
}

pub fn follow_from_now(
    row: &CardPaymentRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    follow(row, 0, ask.now, repos, ask)
}

/// Asks once more at this time. The regular looks go on as they were.
pub fn look_at(
    row: &CardPaymentRow,
    at: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let effect = Effect::FollowPayment {
        payment: row.id.clone(),
        asked: None,
    };
    let press: Id<openmind_core::id::EffectRow> = ask.new_id()?;
    let once = format!("look:{press}");
    let lane = format!("payment-news:{}", row.id);
    plan(effect, (once, lane), at, (repos, ask))
}

/// Asks once more now. The regular looks go on as they were.
pub fn look_once(row: &CardPaymentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    look_at(row, ask.now, repos, ask)
}

/// It was paid, but there is nothing to give for it any more. So the order is over, and the money
/// goes back the way it came. The books never saw it.
pub fn send_back(mut row: CardPaymentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    note_sent_back(&mut row, repos, ask)?;
    give_all_back(&row, ask.now, repos, ask)?;
    ends(row, repos, ask)
}

/// Where the money of a payment comes from.
#[derive(Clone)]
enum From {
    Form,
    /// The form also saves the card, for memberships.
    FormToKeep(Payer),
    Saved(ProviderCustomer, ProviderMethod),
    /// Someone chose it in the payment box.
    Here(CardHere, Whose),
    /// A card is held to a reader on the counter.
    Reader(ProviderReader),
    /// The saved card was removed, or belongs to an account that the merchant no longer has.
    Gone,
}

/// The reader that asks for the card, if one does.
pub fn reader_of(
    row: &CardPaymentRow,
    repos: &dyn Repos,
) -> Result<Option<ProviderReader>, DbFault> {
    let Some(reader) = &row.reader else {
        return Ok(None);
    };
    let reader = repos.card_readers().get(reader)?;
    let reader = reader.ok_or(DbFault::Corrupt {
        column: "reader_id",
    })?;
    Ok(Some(reader.known_as))
}

#[derive(Clone)]
enum Whose {
    /// Nobody keeps it.
    Nobody,
    /// It is kept for this person from now on.
    Keeps(Payer),
    /// This one keeps it already.
    Known(ProviderCustomer),
}

/// `None`: there is no such card any more.
fn saved(
    card: &Id<PaymentMethod>,
    repos: &dyn Repos,
) -> Result<Option<(ProviderCustomer, ProviderMethod)>, DbFault> {
    let Some(card) = repos.saved_cards().get(card)? else {
        return Ok(None);
    };
    let customer = repos.saved_cards().customer(&card.payer)?;
    Ok(customer.map(|customer| (customer, card.known_as)))
}

/// Whoever chose a card can still remove it before it is asked.
fn still_kept(
    card: &Id<PaymentMethod>,
    repos: &dyn Repos,
) -> Result<Option<(ProviderCustomer, ProviderMethod)>, DbFault> {
    let row = repos.saved_cards().get(card)?;
    if row.is_some_and(|row| row.is_usable()) {
        saved(card, repos)
    } else {
        Ok(None)
    }
}

fn from(row: &CardPaymentRow, order: &OrderRow, repos: &dyn Repos) -> Result<From, DbFault> {
    if let Some(reader) = reader_of(row, repos)? {
        return Ok(From::Reader(reader));
    }
    let Some(card) = &row.card else {
        let lines = repos.orders().lines(&order.id)?;
        let keep = kept_for(row, order, &lines);
        return Ok(match &row.here {
            Some(InBox {
                with: BoxCard::Typed(typed),
                ..
            }) => {
                let whose = keep.map_or(Whose::Nobody, Whose::Keeps);
                From::Here(CardHere::Typed(typed.clone()), whose)
            }
            Some(InBox {
                with: BoxCard::Saved(card),
                ..
            }) => still_kept(card, repos)?.map_or(From::Gone, |(customer, method)| {
                From::Here(CardHere::Saved(method), Whose::Known(customer))
            }),
            None => keep.map_or(From::Form, From::FormToKeep),
        });
    };
    let known = saved(card, repos)?;
    Ok(known.map_or(From::Gone, |(customer, method)| {
        From::Saved(customer, method)
    }))
}

/// What is known of a payment when we ask about it.
struct Facts {
    row: CardPaymentRow,
    order: OrderRow,
    from: From,
    account: Rc<dyn Payments>,
    /// The person gave the order up in the payment box, where this payment was begun.
    was_left: bool,
}

/// `None`: the payment or its account is not there any more.
fn facts(outside: Outside<'_>, id: &Id<Payment>) -> Result<Option<Facts>, DbFault> {
    let mut found: Option<(CardPaymentRow, OrderRow, From, AccountRow)> = None;
    let mut was_left = false;
    outside.store.look(&mut |repos| {
        let Some(row) = repos.card_payments().get(id)? else {
            return Ok(());
        };
        let Some(order) = repos.orders().get(&row.order)? else {
            return Ok(());
        };
        // A bill that was left there can still be paid in another way.
        was_left = row.here.is_some() && repos.payment_box().was_left(&order.id)?;
        let from = from(&row, &order, repos)?;
        let account = account_of(&row.merchant, repos)?;
        found = account.map(|account| (row, order, from, account));
        Ok(())
    })?;
    let Some((row, order, from, account)) = found else {
        return Ok(None);
    };
    let account = open(&account, &outside.secrets.root, outside.accounts)?;
    Ok(account.map(|account| Facts {
        row,
        order,
        from,
        account,
        was_left,
    }))
}

/// What we learned, if anything, and what went wrong.
struct Heard {
    seen: Option<PaymentSeen>,
    /// Why it ends, if it does.
    why: Option<PaymentFailure>,
    event: Option<PaymentEvent>,
    fault: Option<ServiceFault>,
}

impl Heard {
    fn seen(seen: PaymentSeen) -> Self {
        Self {
            seen: Some(seen),
            why: None,
            event: None,
            fault: None,
        }
    }

    fn event(event: PaymentEvent) -> Self {
        Self {
            seen: None,
            why: None,
            event: Some(event),
            fault: None,
        }
    }

    fn nothing(fault: ServiceFault) -> Self {
        Self {
            seen: None,
            why: None,
            event: None,
            fault: Some(fault),
        }
    }

    fn written(written: Written<PaymentSeen>) -> Self {
        match written {
            Written::Done(seen) => Self::seen(seen),
            Written::Maybe(fault) => Self {
                event: Some(PaymentEvent::AnswerLost),
                ..Self::nothing(fault)
            },
            Written::Not(fault) => Self::nothing(fault),
        }
    }
}

/// A clear no to a payment that never began: nothing can come of it.
fn is_final(fault: &ServiceFault) -> bool {
    match fault.kind {
        FaultKind::SignIn | FaultKind::Refused | FaultKind::NotFound => true,
        FaultKind::RateLimited | FaultKind::Down | FaultKind::ChangedFormat => false,
    }
}

/// How the provider is to take the money.
async fn way(facts: &Facts, store: &dyn Store) -> Result<Written<PayHow>, DbFault> {
    let once = facts.row.id.as_str();
    let how = match &facts.from {
        From::Form | From::Gone => PayHow::Form { customer: None },
        From::Reader(_) => PayHow::Reader,
        From::FormToKeep(payer) => match customer(&*facts.account, store, (payer, once)).await? {
            Written::Done(customer) => PayHow::FormAndKeep { customer },
            Written::Maybe(fault) => return Ok(Written::Maybe(fault)),
            Written::Not(fault) => return Ok(Written::Not(fault)),
        },
        From::Here(_, Whose::Nobody) => PayHow::Here {
            customer: None,
            keeps: false,
        },
        From::Here(_, Whose::Known(customer)) => PayHow::Here {
            customer: Some(customer.clone()),
            keeps: false,
        },
        From::Here(_, Whose::Keeps(payer)) => {
            match customer(&*facts.account, store, (payer, once)).await? {
                Written::Done(customer) => PayHow::Here {
                    customer: Some(customer),
                    keeps: true,
                },
                Written::Maybe(fault) => return Ok(Written::Maybe(fault)),
                Written::Not(fault) => return Ok(Written::Not(fault)),
            }
        }
        From::Saved(customer, method) => PayHow::Saved {
            customer: customer.clone(),
            method: method.clone(),
        },
    };
    Ok(Written::Done(how))
}

async fn start(facts: &Facts, store: &dyn Store) -> Result<Heard, DbFault> {
    let Facts { row, order, .. } = facts;
    let refused = |fault: ServiceFault| {
        let is_over = row.state == PaymentState::Starting && is_final(&fault);
        Heard {
            event: is_over.then_some(PaymentEvent::Shows(Shown::Unknown)),
            ..Heard::nothing(fault)
        }
    };
    let how = match way(facts, store).await? {
        Written::Done(how) => how,
        // The payment itself was not sent yet.
        Written::Maybe(fault) => return Ok(Heard::nothing(fault)),
        Written::Not(fault) => return Ok(refused(fault)),
    };
    let ask = PaymentAsk {
        payment: row.id.clone(),
        money: Money {
            amount: row.amount,
            currency: order.currency,
        },
        how,
    };
    Ok(match facts.account.start(&ask).await {
        Written::Not(fault) => refused(fault),
        written @ (Written::Done(_) | Written::Maybe(_)) => Heard::written(written),
    })
}

fn has_waited(row: &CardPaymentRow, now: Timestamp) -> bool {
    row.waits_for_our_go() && after(row.created_at, WAITS_FOR) <= now
}

/// When a form stops taking money. A bill has no end of its own, but its form has.
fn closes_at(row: &CardPaymentRow, order: &OrderRow) -> Option<Timestamp> {
    let is_form = row.card.is_none();
    let own = is_form.then(|| after(row.created_at, HOLDS));
    order.expires_at.or(own)
}

/// Whether the payment may still go on as it stands.
fn is_wanted(row: &CardPaymentRow, order: &OrderRow, now: Timestamp) -> bool {
    let is_over = closes_at(row, order).is_some_and(|until| until <= now);
    // Nobody is there to try another card.
    let is_declined = row.card.is_some() && row.state == PaymentState::NeedsClient;
    row.state != PaymentState::Cancelling
        && order.state == OrderState::AwaitingPayment
        && !is_over
        && !is_declined
}

async fn look_from(
    from: &From,
    account: &dyn Payments,
    known_as: &ProviderPayment,
) -> Result<PaymentSeen, ServiceFault> {
    match from {
        From::Reader(reader) => account.look_at(reader, known_as).await,
        From::Here(..) | From::Form | From::FormToKeep(_) | From::Saved(..) | From::Gone => {
            account.look(known_as).await
        }
    }
}

/// Has the reader ask for a card. If it does not, this try is over, and staff see why.
async fn show_on(facts: &Facts, known_as: &ProviderPayment, reader: &ProviderReader) -> Heard {
    let Facts { row, account, .. } = facts;
    let over = |why: PaymentFailure| Heard {
        why: Some(why),
        ..Heard::event(PaymentEvent::CancelAsked)
    };
    match account.show_on(reader, &row.id, known_as).await {
        Written::Done(OnReader::Shown) => Heard::event(PaymentEvent::Shows(Shown::NeedsClient)),
        Written::Done(OnReader::Off) => over(PaymentFailure::ReaderOff),
        Written::Done(OnReader::Busy) => over(PaymentFailure::ReaderBusy),
        Written::Not(fault) if is_final(&fault) => Heard {
            fault: Some(fault),
            ..over(PaymentFailure::NotTaken)
        },
        Written::Not(fault) => Heard::nothing(fault),
        Written::Maybe(fault) => Heard {
            event: Some(PaymentEvent::AnswerLost),
            ..Heard::nothing(fault)
        },
    }
}

/// Nobody can pay it any more. The reader is cleared before that, because a payment cannot be
/// cancelled under it, and after, in case it was asked in between.
async fn cancel(facts: &Facts, known_as: &ProviderPayment) -> Heard {
    let From::Reader(reader) = &facts.from else {
        return Heard::written(facts.account.cancel(known_as).await);
    };
    facts.account.take_off(reader, known_as).await;
    let cancelled = facts.account.cancel(known_as).await;
    facts.account.take_off(reader, known_as).await;
    Heard::written(cancelled)
}

/// What the provider shows, and then our own part, where it waits for us.
async fn look(
    facts: &Facts,
    known_as: &ProviderPayment,
    (is_wanted, now): (bool, Timestamp),
) -> Heard {
    let seen = match look_from(&facts.from, &*facts.account, known_as).await {
        Ok(seen) => seen,
        Err(fault) => return Heard::nothing(fault),
    };
    if is_untried(&facts.row, &seen) {
        return go(facts, known_as, (is_wanted, now)).await;
    }
    if matches!(facts.from, From::Gone) && seen.waits_for == Some(WaitsFor::Us) {
        // The card was removed while the bank checked the person, so nothing can confirm it.
        return go(facts, known_as, (is_wanted, now)).await;
    }
    let is_here = matches!(facts.from, From::Here(..));
    if is_here && is_wanted && seen.waits_for == Some(WaitsFor::Us) {
        // The bank is done with the person, also if they closed the page since.
        let again = facts.account.confirm_again(&facts.row.id, known_as, now);
        return Heard::written(again.await);
    }
    Heard::seen(seen)
}

/// Asks for the money of a payment that waits for our go, or cancels it if nobody expects that any
/// more.
async fn go(
    facts: &Facts,
    known_as: &ProviderPayment,
    (is_wanted, now): (bool, Timestamp),
) -> Heard {
    // The card can be gone since they chose it in the box.
    let is_gone = matches!(facts.from, From::Gone);
    if !is_wanted || is_gone || has_waited(&facts.row, now) {
        return Heard {
            why: is_wanted.then_some(PaymentFailure::NotTaken),
            ..cancel(facts, known_as).await
        };
    }
    match &facts.from {
        From::Here(card, whose) => {
            let keeps = matches!(whose, Whose::Keeps(_));
            take(facts, known_as, card, keeps).await
        }
        From::Reader(reader) => show_on(facts, known_as, reader).await,
        From::Form | From::FormToKeep(_) | From::Saved(..) | From::Gone => {
            Heard::event(PaymentEvent::Shows(Shown::NeedsClient))
        }
    }
}

/// Asks the card for the money. If the provider takes nothing of it, no money can come any more:
/// only our own key could ask again.
async fn take(facts: &Facts, known_as: &ProviderPayment, card: &CardHere, keeps: bool) -> Heard {
    let Facts { row, account, .. } = facts;
    let not_taken = PaymentEvent::Shows(Shown::Unknown);
    match account.take(&row.id, known_as, card, keeps).await {
        Written::Done(seen) if is_untried(row, &seen) => Heard::event(not_taken),
        Written::Not(fault) if is_final(&fault) => Heard {
            event: Some(not_taken),
            ..Heard::nothing(fault)
        },
        written @ (Written::Done(_) | Written::Maybe(_) | Written::Not(_)) => {
            Heard::written(written)
        }
    }
}

async fn ask_provider(facts: &Facts, store: &dyn Store, now: Timestamp) -> Result<Heard, DbFault> {
    let Facts {
        row,
        order,
        account,
        was_left,
        ..
    } = facts;
    let times = Times {
        first_sent: row.created_at,
        now,
    };
    let is_wanted = !was_left && is_wanted(row, order, now);
    let next = next_move(row.state, row.provider.is_some(), is_wanted, times);
    Ok(match (next, &row.provider) {
        (Move::Look, Some(known_as)) => look(facts, known_as, (is_wanted, now)).await,
        (Move::Cancel, Some(known_as)) => cancel(facts, known_as).await,
        (Move::Find, _) => match account.find(&row.id, row.created_at).await {
            Ok(Some(seen)) => Heard::seen(seen),
            Ok(None) => Heard::event(PaymentEvent::Shows(Shown::Unknown)),
            Err(fault) => Heard::nothing(fault),
        },
        (Move::Start | Move::Look | Move::Cancel, _) if matches!(facts.from, From::Gone) => {
            Heard::event(PaymentEvent::Shows(Shown::Unknown))
        }
        // Without its number no card was asked for money. If it is at Stripe after all, only our own
        // key could take money with it.
        (Move::Start | Move::Look | Move::Cancel, None)
            if row.waits_for_our_go() && (!is_wanted || has_waited(row, now)) =>
        {
            let why = if is_wanted {
                PaymentFailure::NotTaken
            } else {
                PaymentFailure::GivenUp
            };
            Heard {
                why: Some(why),
                ..Heard::event(PaymentEvent::Shows(Shown::Unknown))
            }
        }
        (Move::Start | Move::Look | Move::Cancel, _) => return start(facts, store).await,
    })
}

/// The key was refused, so nobody can pay by card until there is a new one.
pub fn note_refused_key(
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let account = account_of(merchant, repos)?;
    let Some(mut account) = account.filter(|account| account.state.takes_cards()) else {
        return Ok(());
    };
    account.state = AccountState::NeedsSignIn;
    repos.connections().keep_card_account(&account, ask.now)?;
    let event = DomainEvent::CardAccountMoved {
        merchant: account.merchant,
        to: account.state,
    };
    repos.events().add(&event, ask.actor, ask.now)
}

fn keep(id: &Id<Payment>, heard: &Heard, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    // It may have moved on while we asked.
    let Some(mut row) = repos.card_payments().get(id)? else {
        return Ok(());
    };
    row.failure = row.failure.or(heard.why);
    let is_refused = |fault: &ServiceFault| fault.kind == FaultKind::SignIn;
    if heard.fault.as_ref().is_some_and(is_refused) {
        note_refused_key(&row.merchant, repos, ask)?;
    }
    match (&heard.seen, heard.event) {
        (Some(seen), _) => hear(row, seen, repos, ask),
        (None, Some(PaymentEvent::CancelAsked)) => stop(
            row,
            heard.why.unwrap_or(PaymentFailure::GivenUp),
            repos,
            ask,
        ),
        (None, Some(event)) => happens(row, event, repos, ask),
        (None, None) => Ok(()),
    }
}

/// What we do by ourselves, once an answer came.
pub fn own_ask(outside: Outside<'_>) -> Ask<'_> {
    Ask {
        actor: &Actor::Job(OwnWork::FollowPayments),
        page: None,
        connection: Connection::Unknown,
        network: "",
        at_box: None,
        session: None,
        desk: None,
        now: outside.clock.now(),
        origin: "",
        ids: outside.ids,
        entropy: outside.entropy,
        secrets: outside.secrets,
        sends_marketing: outside.messages.takes_marketing(),
        outside: None,
        pieces: None,
    }
}

/// What is refused leaves nothing behind, and is no fault. Whether it was kept.
pub fn keep_or_undo(
    outside: Outside<'_>,
    mut act: impl FnMut(&dyn Repos) -> Result<(), Stop>,
) -> Result<bool, DbFault> {
    let mut kept = Ok(());
    outside.store.change(&mut |repos| {
        kept = act(repos);
        Ok(if kept.is_ok() {
            Ending::Keep
        } else {
            Ending::Undo
        })
    })?;
    match kept {
        Err(Stop::Db(fault)) => Err(fault),
        Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) => Ok(false),
        Ok(()) => Ok(true),
    }
}

/// Keeps what was heard, or nothing of it if that is refused. The next look is planned either way.
fn change(
    outside: Outside<'_>,
    id: &Id<Payment>,
    heard: &Heard,
    asked: Option<u32>,
) -> Result<(), DbFault> {
    let ask = own_ask(outside);
    let is_kept = keep_or_undo(outside, |repos| keep(id, heard, repos, &ask))?;
    if let (false, Some(seen)) = (is_kept, &heard.seen) {
        keep_or_undo(outside, |repos| match repos.card_payments().get(id)? {
            Some(row) => cannot_give(row, seen, repos, &ask),
            None => Ok(()),
        })?;
    }
    let Some(asked) = asked else {
        return Ok(());
    };
    outside.store.change(&mut |repos| {
        if let Some(row) = repos.card_payments().get(id)?
            && let Some(at) = ask_again(row.state, asked, ask.now)
        {
            let at = while_down(at, heard.fault.as_ref(), ask.now);
            let order = repos.orders().get(&row.order)?;
            let until = order.and_then(|order| closes_at(&row, &order));
            let at = until.map_or(at, |until| at.min(in_time(until, ask.now)));
            let at = at_counter(&row, ask.now).map_or(at, |soon| at.min(soon));
            follow(&row, asked.saturating_add(1), at, repos, &ask)?;
        }
        Ok(Ending::Keep)
    })
}

/// The next sale waits for the reader, and Stripe has no news of one that has let go of a payment.
fn at_counter(row: &CardPaymentRow, now: Timestamp) -> Option<Timestamp> {
    let is_soon = row.reader.is_some() && now < after(row.created_at, SOON_FOR);
    is_soon.then(|| after(now, SOON))
}

/// The form must not take money for longer than the prices hold. If it could not be closed at the
/// end, we wait as long again as it is over by now.
fn in_time(until: Timestamp, now: Timestamp) -> Timestamp {
    let over_by = now.duration_since(until);
    if over_by.is_negative() {
        until
    } else {
        after(now, over_by.max(SignedDuration::from_secs(10)))
    }
}

/// What a look came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answered {
    Well,
    Badly(ServiceFault),
    /// The provider was not asked.
    Nothing,
}

/// Of a look that nobody plans again. What we were told of is not forgotten while the merchant looks
/// for a new key.
pub fn outcome(fault: ServiceFault) -> Written<()> {
    if fault.kind == FaultKind::SignIn {
        Written::Maybe(fault)
    } else {
        Written::Not(fault)
    }
}

/// When to ask again. Soon enough to hear when a provider that is down is back.
pub fn while_down(at: Timestamp, fault: Option<&ServiceFault>, now: Timestamp) -> Timestamp {
    if fault.is_some_and(outages::fails) {
        at.min(after(now, outages::LONGEST_REST))
    } else {
        at
    }
}

/// Asks about a payment. `None`: there is nothing to ask. With a number it plans the next time
/// itself.
pub async fn ask_about(
    outside: Outside<'_>,
    id: &Id<Payment>,
    asked: Option<u32>,
) -> Result<Option<Answered>, DbFault> {
    let Some(facts) = facts(outside, id)? else {
        return Ok(None);
    };
    if asked.is_some() && !facts.row.state.is_open() {
        return Ok(None);
    }
    let mut heard = ask_provider(&facts, outside.store, outside.clock.now()).await?;
    let is_new = facts.row.waits_for_our_go() && facts.row.provider.is_none();
    if is_new && heard.seen.is_some() {
        // Its number is kept before the card is asked for money. The person may have left since.
        change(outside, id, &heard, None)?;
        let Some(facts) = self::facts(outside, id)? else {
            return Ok(None);
        };
        heard = ask_provider(&facts, outside.store, outside.clock.now()).await?;
    }
    change(outside, id, &heard, asked)?;
    Ok(Some(match (heard.fault, heard.seen) {
        (Some(fault), _) => Answered::Badly(fault),
        (None, Some(_)) => Answered::Well,
        (None, None) => Answered::Nothing,
    }))
}
