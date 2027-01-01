//! Asks the provider to pay money back by card, and follows it until it arrived or came back.

use std::rc::Rc;

use jiff::{SignedDuration, Timestamp};
use openmind_core::id::{EffectRow, Id, Merchant, Refund};
use openmind_core::money::Cents;
use openmind_core::payment::{RefundEvent, RefundState, Settle, settle};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::Effect;
use openmind_ports::payments::{Payments, ProviderPayment, RefundAsk, RefundSeen};
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::card_refunds::CardRefundRow;
use openmind_ports::repos::connections::AccountRow;
use openmind_ports::repos::{Ending, Repos};
use openmind_ports::service::{FaultKind, SafeCode, ServiceFault, Written};

use super::follow::{Answered, keep_or_undo, note_refused_key, own_ask, plan, while_down};
use crate::action::{Ask, Stop};
use crate::card_accounts::{account_of, open};
use crate::effects::Outside;
use crate::sales::refund::undo;
use crate::telling::receipts;

/// Why it goes back, for the row.
const UNUSED: &str = "There was nothing to give for it any more";

/// Asks about it once `at` has come. The first time, this is what sends it.
pub fn follow(
    refund: &Id<Refund>,
    asked: u32,
    at: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let effect = Effect::FollowRefund {
        refund: refund.clone(),
        asked: Some(asked),
    };
    let once = format!("follow:{refund}:{asked}");
    plan(effect, (once, format!("refund:{refund}")), at, (repos, ask))
}

/// Sends back all of a payment that the order got nothing for, once `at` has come.
pub fn give_all_back(
    payment: &CardPaymentRow,
    at: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let row = CardRefundRow {
        id: ask.new_id()?,
        payment: payment.id.clone(),
        is_unused: true,
        line: None,
        amount: payment.amount,
        unearned: Cents::ZERO,
        earned: Cents::ZERO,
        state: RefundState::Starting,
        provider: None,
        created_at: at,
    };
    repos.card_refunds().add_unused(&row, UNUSED, None)?;
    follow(&row.id, 0, at, repos, ask)
}

/// It did not arrive. The client is still owed it, so it is tried again, and again each day.
fn try_later(row: &CardRefundRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let Some(payment) = repos.card_payments().get(&row.payment)? else {
        return Ok(());
    };
    let before = repos.card_refunds().of_payment(&row.payment)?.len();
    let hours = u32::try_from(before)
        .ok()
        .and_then(|before| 1_i64.checked_shl(before.saturating_sub(1).min(5)))
        .map_or(24, |hours| hours.min(24));
    let at = after(ask.now, SignedDuration::from_hours(hours));
    give_all_back(&payment, at, repos, ask)
}

/// A merchant has a key again. What was let go with the last one is sent again.
pub fn go_on(merchant: &Id<Merchant>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    for id in repos.card_refunds().given_up(merchant)? {
        if let Some(payment) = repos.card_payments().get(&id)? {
            give_all_back(&payment, ask.now, repos, ask)?;
        }
    }
    Ok(())
}

/// We can no longer ask about it, because the account goes. What the provider works on goes its
/// way. The rest counts as not sent.
pub fn let_go(mut row: CardRefundRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let is_sent = row.state == RefundState::Processing;
    row.state = if is_sent {
        RefundState::Succeeded
    } else {
        RefundState::Failed
    };
    repos.card_refunds().change(&row)?;
    match (row.is_unused, is_sent) {
        (true, _) => Ok(()),
        (false, true) => tell(&row, repos, ask),
        (false, false) => undo(&row, repos, ask),
    }
}

/// Something about the refunds of this payment changed. A bank may send one back long after it was
/// over, so we look at that as well.
pub fn look_at_all(
    payment: &CardPaymentRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    for row in repos.card_refunds().of_payment(&payment.id)? {
        let refund = row.id;
        if row.provider.is_none() || row.state == RefundState::Failed {
            continue;
        }
        let press: Id<EffectRow> = ask.new_id()?;
        let lane = format!("refund-news:{refund}");
        let effect = Effect::FollowRefund {
            refund,
            asked: None,
        };
        let once = format!("look:{press}");
        plan(effect, (once, lane), ask.now, (repos, ask))?;
    }
    Ok(())
}

/// What is known of a refund when we ask about it.
struct Facts {
    row: CardRefundRow,
    payment: ProviderPayment,
    account: Rc<dyn Payments>,
}

/// `None`: the refund or its account is not there any more.
fn facts(outside: Outside<'_>, id: &Id<Refund>) -> Result<Option<Facts>, DbFault> {
    let mut found: Option<(CardRefundRow, CardPaymentRow, AccountRow)> = None;
    outside.store.look(&mut |repos| {
        let Some(row) = repos.card_refunds().get(id)? else {
            return Ok(());
        };
        let Some(payment) = repos.card_payments().get(&row.payment)? else {
            return Ok(());
        };
        let account = account_of(&payment.merchant, repos)?;
        found = account.map(|account| (row, payment, account));
        Ok(())
    })?;
    let Some((row, payment, account)) = found else {
        return Ok(None);
    };
    let account = open(&account, &outside.secrets.root, outside.accounts)?;
    Ok(account
        .zip(payment.provider)
        .map(|(account, payment)| Facts {
            row,
            payment,
            account,
        }))
}

enum Heard {
    Seen(RefundSeen),
    /// We learned something from the fault itself.
    Event(RefundEvent, ServiceFault),
    Nothing(ServiceFault),
}

impl Heard {
    fn fault(&self) -> Option<&ServiceFault> {
        match self {
            Self::Seen(_) => None,
            Self::Event(_, fault) | Self::Nothing(fault) => Some(fault),
        }
    }
}

/// `is_new`: no earlier request can have paid it back, so a clear no is the end.
async fn send(facts: &Facts, is_new: bool) -> Heard {
    let ask = RefundAsk {
        refund: facts.row.id.clone(),
        payment: facts.payment.clone(),
        amount: facts.row.amount,
    };
    match facts.account.refund(&ask).await {
        Written::Done(seen) => Heard::Seen(seen),
        Written::Maybe(fault) => Heard::Event(RefundEvent::AnswerLost, fault),
        // Someone did it at the provider itself, or our own answer was lost.
        Written::Not(fault) if facts.row.is_unused && is_back_already(&fault) => {
            find_by_whom(facts, fault).await
        }
        Written::Not(fault) => match fault.kind {
            FaultKind::Refused | FaultKind::NotFound if is_new => {
                Heard::Event(RefundEvent::Failed, fault)
            }
            FaultKind::Refused
            | FaultKind::NotFound
            | FaultKind::SignIn
            | FaultKind::RateLimited
            | FaultKind::Down
            | FaultKind::ChangedFormat => Heard::Nothing(fault),
        },
    }
}

/// All of it is back, so one of its refunds is the one we wanted, whoever made it. If its bank
/// sends it back, we have to know it.
async fn find_by_whom(facts: &Facts, fault: ServiceFault) -> Heard {
    match facts.account.refunds_of(&facts.payment).await {
        Err(fault) => Heard::Nothing(fault),
        Ok(all) => {
            let mut all = all.into_iter();
            let whole =
                all.find(|seen| seen.state != RefundState::Failed && is_of(seen, &facts.row));
            // In parts. Then there is no single one to follow.
            whole.map_or(Heard::Event(RefundEvent::Succeeded, fault), Heard::Seen)
        }
    }
}

fn is_back_already(fault: &ServiceFault) -> bool {
    let code = fault.code.as_ref().map(SafeCode::as_str);
    code == Some("charge_already_refunded")
}

/// After a while the provider may have forgotten our request, and would pay a second time. So we
/// first look whether it did.
async fn find_or_send(facts: &Facts) -> Heard {
    match facts.account.refunds_of(&facts.payment).await {
        Err(fault) => Heard::Nothing(fault),
        Ok(all) => {
            let mut all = all.into_iter();
            match all.find(|seen| seen.ours.as_ref() == Some(&facts.row.id)) {
                Some(seen) => Heard::Seen(seen),
                None => send(facts, true).await,
            }
        }
    }
}

async fn ask_provider(facts: &Facts, now: Timestamp) -> Heard {
    let row = &facts.row;
    match (&row.provider, settle(row.created_at, now)) {
        (Some(known_as), _) => match facts.account.look_refund(known_as).await {
            Ok(seen) => Heard::Seen(seen),
            Err(fault) => Heard::Nothing(fault),
        },
        (None, Settle::SendAgain) => send(facts, row.state == RefundState::Starting).await,
        (None, Settle::LookUp) => find_or_send(facts).await,
    }
}

/// Of money that came for nothing all goes back, so whoever does that does what we wanted.
fn is_of(seen: &RefundSeen, row: &CardRefundRow) -> bool {
    let is_ours = seen.ours.as_ref() == Some(&row.id);
    seen.amount == row.amount && (is_ours || row.is_unused)
}

/// `None`: what it shows has not begun to count yet.
fn shown(state: RefundState) -> Option<RefundEvent> {
    match state {
        RefundState::Processing => Some(RefundEvent::Processing),
        RefundState::Succeeded => Some(RefundEvent::Succeeded),
        RefundState::Failed => Some(RefundEvent::Failed),
        RefundState::Starting | RefundState::Uncertain => None,
    }
}

fn keep(id: &Id<Refund>, heard: &Heard, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    // It may have moved on while we asked.
    let Some(mut row) = repos.card_refunds().get(id)? else {
        return Ok(());
    };
    if heard
        .fault()
        .is_some_and(|fault| fault.kind == FaultKind::SignIn)
        && let Some(payment) = repos.card_payments().get(&row.payment)?
    {
        note_refused_key(&payment.merchant, repos, ask)?;
    }
    let event = match heard {
        Heard::Seen(seen) if is_of(seen, &row) => {
            row.provider = Some(seen.refund.clone());
            shown(seen.state)
        }
        Heard::Event(event, _) => Some(*event),
        // An answer about something else changes nothing. The next one tells.
        Heard::Seen(_) | Heard::Nothing(_) => None,
    };
    let Some(Ok(next)) = event.map(|event| row.state.next(event)) else {
        return Ok(());
    };
    let is_back = next == RefundState::Failed && row.state != next;
    let is_new = next == RefundState::Succeeded && row.state != next;
    row.state = next;
    repos.card_refunds().change(&row)?;
    match (is_back, row.is_unused) {
        (true, true) => Ok(try_later(&row, repos, ask)?),
        (true, false) => undo(&row, repos, ask),
        (false, false) if is_new => tell(&row, repos, ask),
        (false, _) => Ok(()),
    }
}

/// The client hears of it once the provider sent it.
fn tell(row: &CardRefundRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let payment = repos.card_payments().get(&row.payment)?;
    let order = match payment {
        Some(payment) => repos.orders().get(&payment.order)?,
        None => None,
    };
    if let Some(order) = order {
        receipts::plan(&order, Some(&row.id), repos, ask)?;
    }
    Ok(())
}

/// Asks about a refund, or sends it. `None`: there is nothing to ask. With a number it plans the
/// next time itself.
pub async fn ask_about(
    outside: Outside<'_>,
    id: &Id<Refund>,
    asked: Option<u32>,
) -> Result<Option<Answered>, DbFault> {
    let Some(facts) = facts(outside, id)? else {
        return Ok(None);
    };
    let now = outside.clock.now();
    if asked.is_some() && facts.row.state.ask_again(0, now).is_none() {
        return Ok(None);
    }
    let heard = ask_provider(&facts, now).await;
    let ask = own_ask(outside);
    keep_or_undo(outside, |repos| keep(id, &heard, repos, &ask))?;
    let answered = match heard.fault() {
        Some(fault) => Answered::Badly(fault.clone()),
        None => Answered::Well,
    };
    let Some(asked) = asked else {
        return Ok(Some(answered));
    };
    outside.store.change(&mut |repos| {
        if let Some(row) = repos.card_refunds().get(id)?
            && let Some(at) = row.state.ask_again(asked, ask.now)
        {
            let at = while_down(at, heard.fault(), ask.now);
            follow(id, asked.saturating_add(1), at, repos, &ask)?;
        }
        Ok(Ending::Keep)
    })?;
    Ok(Some(answered))
}
