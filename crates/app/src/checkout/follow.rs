//! Asks the provider about a payment until it is over, whoever else tells us of it.

use std::rc::Rc;

use jiff::{SignedDuration, Timestamp};
use openmind_core::access::{Actor, OwnWork};
use openmind_core::card_account::AccountState;
use openmind_core::id::{Id, Merchant, Payment, Refund};
use openmind_core::money::Money;
use openmind_core::payment::{
    Closed, Move, PaymentEvent, PaymentState, Shown, Times, ask_again, next_move,
};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::{Effect, NewEffect};
use openmind_ports::payments::{PayHow, PaymentAsk, PaymentSeen, Payments, RefundAsk};
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::connections::AccountRow;
use openmind_ports::repos::orders::OrderRow;
use openmind_ports::repos::{DomainEvent, Ending, Repos};
use openmind_ports::service::{FaultKind, SafeCode, ServiceFault, Written};

use super::settle::{ends, happens, hear, note_sent_back};
use crate::action::{Ask, Stop};
use crate::card_accounts::{account_of, open};
use crate::effects::Outside;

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

/// Asks once more now. The regular looks go on as they were.
pub fn look_once(row: &CardPaymentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let effect = Effect::FollowPayment {
        payment: row.id.clone(),
        asked: None,
    };
    let press: Id<openmind_core::id::EffectRow> = ask.new_id()?;
    let once = format!("look:{press}");
    let lane = format!("payment-news:{}", row.id);
    plan(effect, (once, lane), ask.now, (repos, ask))
}

/// It was paid, but there is nothing to give for it any more. So the order is over, and the money
/// goes back the way it came. The books never saw it.
pub fn send_back(mut row: CardPaymentRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    note_sent_back(&mut row, repos, ask)?;
    let effect = Effect::SendMoneyBack {
        payment: row.id.clone(),
        refund: ask.new_id()?,
    };
    let once = format!("back:{}", row.id);
    let lane = format!("refund:{}", row.id);
    plan(effect, (once, lane), ask.now, (repos, ask))?;
    ends(row, repos, ask)
}

/// What is known of a payment when we ask about it.
struct Facts {
    row: CardPaymentRow,
    order: OrderRow,
    account: Rc<dyn Payments>,
}

/// `None`: the payment or its account is not there any more.
fn facts(outside: Outside<'_>, id: &Id<Payment>) -> Result<Option<Facts>, DbFault> {
    let mut found: Option<(CardPaymentRow, OrderRow, AccountRow)> = None;
    outside.store.look(&mut |repos| {
        let Some(row) = repos.card_payments().get(id)? else {
            return Ok(());
        };
        let order = repos.orders().get(&row.order)?;
        let account = account_of(&row.merchant, repos)?;
        found = order
            .zip(account)
            .map(|(order, account)| (row, order, account));
        Ok(())
    })?;
    let Some((row, order, account)) = found else {
        return Ok(None);
    };
    let account = open(&account, &outside.secrets.root, outside.accounts)?;
    Ok(account.map(|account| Facts {
        row,
        order,
        account,
    }))
}

/// What we learned, if anything, and what went wrong.
struct Heard {
    seen: Option<PaymentSeen>,
    event: Option<PaymentEvent>,
    fault: Option<ServiceFault>,
}

impl Heard {
    fn seen(seen: PaymentSeen) -> Self {
        Self {
            seen: Some(seen),
            event: None,
            fault: None,
        }
    }

    fn event(event: PaymentEvent) -> Self {
        Self {
            seen: None,
            event: Some(event),
            fault: None,
        }
    }

    fn nothing(fault: ServiceFault) -> Self {
        Self {
            seen: None,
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

async fn start(facts: &Facts) -> Heard {
    let Facts {
        row,
        order,
        account,
    } = facts;
    let ask = PaymentAsk {
        payment: row.id.clone(),
        money: Money {
            amount: row.amount,
            currency: order.currency,
        },
        how: PayHow::Form { customer: None },
    };
    match account.start(&ask).await {
        Written::Not(fault) if row.state == PaymentState::Starting && is_final(&fault) => Heard {
            event: Some(PaymentEvent::Shows(Shown::Closed(Closed::Declined))),
            ..Heard::nothing(fault)
        },
        written @ (Written::Done(_) | Written::Maybe(_) | Written::Not(_)) => {
            Heard::written(written)
        }
    }
}

async fn ask_provider(facts: &Facts, now: Timestamp) -> Heard {
    let Facts {
        row,
        order,
        account,
    } = facts;
    let is_over = order.expires_at.is_some_and(|until| until <= now);
    let is_wanted = row.state != PaymentState::Cancelling && !is_over;
    let times = Times {
        first_sent: row.created_at,
        now,
    };
    let looked = |looked: Result<PaymentSeen, ServiceFault>| match looked {
        Ok(seen) => Heard::seen(seen),
        Err(fault) => Heard::nothing(fault),
    };
    let next = next_move(row.state, row.provider.is_some(), is_wanted, times);
    match (next, &row.provider) {
        (Move::Look, Some(known_as)) => looked(account.look(known_as).await),
        (Move::Cancel, Some(known_as)) => Heard::written(account.cancel(known_as).await),
        (Move::Find, _) => match account.find(&row.id, row.created_at).await {
            Ok(Some(seen)) => Heard::seen(seen),
            Ok(None) => Heard::event(PaymentEvent::Shows(Shown::Unknown)),
            Err(fault) => Heard::nothing(fault),
        },
        (Move::Start | Move::Look | Move::Cancel, _) => start(facts).await,
    }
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
    let Some(row) = repos.card_payments().get(id)? else {
        return Ok(());
    };
    let is_refused = |fault: &ServiceFault| fault.kind == FaultKind::SignIn;
    if heard.fault.as_ref().is_some_and(is_refused) {
        note_refused_key(&row.merchant, repos, ask)?;
    }
    match (&heard.seen, heard.event) {
        (Some(seen), _) => hear(row, seen, repos, ask),
        (None, Some(event)) => happens(row, event, repos, ask),
        (None, None) => Ok(()),
    }
}

/// What we do by ourselves, once an answer came.
pub fn own_ask(outside: Outside<'_>) -> Ask<'_> {
    Ask {
        actor: &Actor::Job(OwnWork::FollowPayments),
        session: None,
        now: outside.clock.now(),
        origin: "",
        ids: outside.ids,
        entropy: outside.entropy,
        secrets: outside.secrets,
        outside: None,
    }
}

/// What is refused leaves nothing behind, and is no fault.
pub fn keep_or_undo(
    outside: Outside<'_>,
    mut act: impl FnMut(&dyn Repos) -> Result<(), Stop>,
) -> Result<(), DbFault> {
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
        Err(Stop::Refused(_) | Stop::RefusedAndNoted(_)) | Ok(()) => Ok(()),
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
    keep_or_undo(outside, |repos| keep(id, heard, repos, &ask))?;
    let Some(asked) = asked else {
        return Ok(());
    };
    outside.store.change(&mut |repos| {
        if let Some(row) = repos.card_payments().get(id)?
            && let Some(at) = ask_again(row.state, asked, ask.now)
        {
            follow(&row, asked.saturating_add(1), at, repos, &ask)?;
        }
        Ok(Ending::Keep)
    })
}

/// Asks about a payment. `None`: there is nothing to ask. With a number it plans the next time, so
/// a fault does not matter. Without one the answer says whether to try again.
pub async fn ask_about(
    outside: Outside<'_>,
    id: &Id<Payment>,
    asked: Option<u32>,
) -> Result<Option<Written<()>>, DbFault> {
    let Some(facts) = facts(outside, id)? else {
        return Ok(None);
    };
    if asked.is_some() && !facts.row.state.is_open() {
        return Ok(None);
    }
    let heard = ask_provider(&facts, outside.clock.now()).await;
    change(outside, id, &heard, asked)?;
    Ok(Some(match heard.fault {
        Some(fault) if asked.is_none() => Written::Not(fault),
        Some(_) | None => Written::Done(()),
    }))
}

/// Pays back all of a payment. Its answer may be lost as often as it likes: the number is the
/// same, and Stripe never pays back more than it took.
pub async fn pay_back(
    outside: Outside<'_>,
    id: &Id<Payment>,
    refund: &Id<Refund>,
) -> Result<Option<Written<()>>, DbFault> {
    let Some(Facts { row, account, .. }) = facts(outside, id)? else {
        return Ok(None);
    };
    let Some(payment) = row.provider else {
        return Ok(None);
    };
    let ask = RefundAsk {
        refund: refund.clone(),
        payment,
        amount: row.amount,
    };
    Ok(Some(match account.refund(&ask).await {
        Written::Done(_) => Written::Done(()),
        Written::Not(fault) if is_back_already(&fault) => Written::Done(()),
        Written::Maybe(fault) => Written::Maybe(fault),
        Written::Not(fault) => Written::Not(fault),
    }))
}

fn is_back_already(fault: &ServiceFault) -> bool {
    let code = fault.code.as_ref().map(SafeCode::as_str);
    code == Some("charge_already_refunded")
}
