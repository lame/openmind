//! Reads what came into the balance of each merchant at the provider and what left it, and writes in
//! the books what they do not know yet: fees, disputes and payouts.

use std::rc::Rc;

use jiff::civil::Date;
use jiff::{SignedDuration, Timestamp};
use openmind_core::balance::{
    BalanceLine, Booked, LineKind, Share, book, book_return, book_unseen_return,
};
use openmind_core::books::SourceKind;
use openmind_core::id::{Connection, EffectRow, Id, Merchant, Studio};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::{Cents, Currency};
use openmind_core::payment::{PaymentFailure, PaymentState, RefundState};
use openmind_core::sign_in::after;
use openmind_ports::database::DbFault;
use openmind_ports::effects::Effect;
use openmind_ports::payments::{
    MoneyMove, Moved, MovesAsk, PaymentOf, Payments, ProviderPayout, ProviderRefund,
};
use openmind_ports::repos::balance::{LineRow, PayoutRow, Reading};
use openmind_ports::repos::books::{MerchantRow, Source};
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::card_refunds::CardRefundRow;
use openmind_ports::repos::connections::AccountRow;
use openmind_ports::repos::{Ending, Repos};
use openmind_ports::service::{FaultKind, ServiceFault, Written};

use super::follow::{note_refused_key, outcome, own_ask, plan};
use super::give_back;
use crate::action::Ask;
use crate::books::{Happened, sums, write};
use crate::card_accounts::open;
use crate::deposits;
use crate::effects::Outside;

/// In one go, so that an account that was away for long is read in parts.
const SPAN: SignedDuration = SignedDuration::from_hours(7 * 24);
/// Stripe may show a line a little late, so each time we read this much again.
const OVERLAP: SignedDuration = SignedDuration::from_hours(24);
/// What is newer may still change on our side.
const TOO_NEW: SignedDuration = SignedDuration::from_mins(10);

fn before(time: Timestamp, by: SignedDuration) -> Timestamp {
    time.checked_sub(by).unwrap_or(time)
}

fn plan_to_read(
    account: &Id<Connection>,
    at: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let once: Id<EffectRow> = ask.new_id()?;
    let effect = Effect::ReadBalance(account.clone());
    let names = (format!("balance:{once}"), format!("balance:{account}"));
    plan(effect, names, at, (repos, ask))
}

/// A bank took a payment back or gave it back, or someone may have paid it back at the provider. The
/// balance says how much, once it is old enough to be read.
pub fn read_soon(
    account: &Id<Connection>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    let at = after(
        ask.now,
        TOO_NEW.saturating_add(SignedDuration::from_mins(1)),
    );
    plan_to_read(account, at, repos, ask)
}

/// Of every merchant that takes cards and whose books are kept here.
pub fn read_all(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), DbFault> {
    let merchants = repos.books().merchants()?;
    for account in repos.connections().card_accounts()? {
        let mut merchants = merchants.iter();
        let merchant = merchants.find(|row| row.id == account.merchant);
        if account.state.takes_cards() && merchant.is_some_and(|row| keeper(row).is_some()) {
            plan_to_read(&account.id, ask.now, repos, ask)?;
        }
    }
    Ok(())
}

/// A new account is read from now on. One that comes back is read from where we were.
pub fn begin(
    account: &Id<Connection>,
    last: Option<&Id<Connection>>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), DbFault> {
    if repos.balance().reading(account)?.is_some() {
        return Ok(());
    }
    let last = match last {
        Some(last) => repos.balance().reading(last)?,
        None => None,
    };
    let reading = last.unwrap_or(Reading {
        from: ask.now,
        until: ask.now,
        held: Share::default(),
    });
    repos.balance().keep_reading(account, &reading)
}

fn keeper(row: &MerchantRow) -> Option<KeepsBooks> {
    KeepsBooks::check(row.id.clone(), row.zone.clone(), row.state)
}

/// Whose balance it is.
struct Till {
    id: Id<Connection>,
    keeper: KeepsBooks,
    currency: Currency,
    live_from: Option<Timestamp>,
}

struct Facts {
    till: Till,
    account: Rc<dyn Payments>,
    reading: Reading,
}

/// `None`: there is no such account any more, or the books of its merchant are not kept here.
fn facts(outside: Outside<'_>, id: &Id<Connection>) -> Result<Option<Facts>, DbFault> {
    let mut found: Option<(Till, AccountRow, Reading)> = None;
    outside.store.look(&mut |repos| {
        let account = repos.connections().card_account(id)?;
        let Some(account) = account.filter(|row| row.state.takes_cards()) else {
            return Ok(());
        };
        let mut merchants = repos.books().merchants()?.into_iter();
        let merchant = merchants.find(|row| row.id == account.merchant);
        let reading = repos.balance().reading(id)?;
        let till = merchant.and_then(|row| {
            Some(Till {
                id: id.clone(),
                keeper: keeper(&row)?,
                currency: row.currency,
                live_from: row.live_from,
            })
        });
        found = till
            .zip(reading)
            .map(|(till, reading)| (till, account, reading));
        Ok(())
    })?;
    let Some((till, account, reading)) = found else {
        return Ok(None);
    };
    let account = open(&account, &outside.secrets.root, outside.accounts)?;
    Ok(account.map(|account| Facts {
        till,
        account,
        reading,
    }))
}

/// Every line of that time, the oldest first.
async fn lines_of(
    account: &dyn Payments,
    from: Timestamp,
    until: Timestamp,
) -> Result<Vec<MoneyMove>, ServiceFault> {
    let mut ask = MovesAsk {
        from,
        until,
        after: None,
    };
    let mut all = Vec::new();
    loop {
        let page = account.moves(&ask).await?;
        all.extend(page.moves);
        if page.next.is_none() {
            break;
        }
        ask.after = page.next;
    }
    // They come the newest first, also within one second.
    all.reverse();
    all.sort_by_key(|line| line.at);
    Ok(all)
}

/// Carries out [`Effect::ReadBalance`]. `None`: there is nothing to read.
pub async fn read_balance(
    outside: Outside<'_>,
    id: &Id<Connection>,
) -> Result<Option<Written<()>>, DbFault> {
    let Some(facts) = facts(outside, id)? else {
        return Ok(None);
    };
    let newest = before(outside.clock.now(), TOO_NEW);
    let until = after(facts.reading.until, SPAN).min(newest);
    if until <= facts.reading.until {
        return Ok(Some(Written::Done(())));
    }
    let from = before(facts.reading.until, OVERLAP).max(facts.reading.from);
    let read = lines_of(&*facts.account, from, until).await;
    let ask = own_ask(outside);
    let lines = match read {
        Ok(lines) => lines,
        Err(fault) => {
            if fault.kind == FaultKind::SignIn {
                outside.store.change(&mut |repos| {
                    note_refused_key(facts.till.keeper.id(), repos, &ask)?;
                    Ok(Ending::Keep)
                })?;
            }
            return Ok(Some(outcome(Some(&fault))));
        }
    };
    outside.store.change(&mut |repos| {
        // If it was disconnected meanwhile, whoever comes back goes on from what was kept.
        let account = repos.connections().card_account(id)?;
        if !account.is_some_and(|row| row.state.takes_cards()) {
            return Ok(Ending::Keep);
        }
        let reached = keep(&facts.till, &lines, until, repos, &ask)?;
        if reached == until && until < newest {
            plan_to_read(id, ask.now, repos, &ask)?;
        }
        Ok(Ending::Keep)
    })?;
    Ok(Some(Written::Done(())))
}

/// Keeps the lines that are new. Answers how far it came: a line whose payment we still ask about
/// has to wait, and those after it with it, because a payout depends on what came before.
fn keep(
    till: &Till,
    lines: &[MoneyMove],
    until: Timestamp,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Timestamp, DbFault> {
    let Some(reading) = repos.balance().reading(&till.id)? else {
        return Ok(until);
    };
    let mut held = reading.held;
    let mut reached = until;
    for line in lines {
        if repos.balance().has(till.keeper.id(), &line.id)? {
            continue;
        }
        let Some(found) = find(&line.what, till.keeper.id(), repos)? else {
            reached = line.at;
            break;
        };
        held = keep_one(till, (line, &found), held, (repos, ask))?;
    }
    let reading = Reading {
        until: reached,
        held,
        ..reading
    };
    repos.balance().keep_reading(&till.id, &reading)?;
    Ok(reached)
}

/// What a line is, and the payment here that it is of.
struct Found {
    kind: LineKind,
    payment: Option<CardPaymentRow>,
}

/// `None`: we do not know yet.
fn find(
    what: &Moved,
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
) -> Result<Option<Found>, DbFault> {
    let of = match what {
        Moved::Payment(of) | Moved::Refund { of, .. } => of.clone(),
        Moved::Dispute(payment) => PaymentOf {
            payment: payment.clone(),
            ours: None,
        },
        Moved::Payout { .. } => return Ok(Some(of_nothing(LineKind::Payout))),
        Moved::ProviderFee => return Ok(Some(of_nothing(LineKind::ProviderFee))),
        Moved::Other(_) => return Ok(Some(of_nothing(LineKind::Unknown))),
    };
    let Some(payment) = payment_of(&of, merchant, repos)? else {
        return Ok(Some(of_nothing(LineKind::Elsewhere)));
    };
    if payment.state.is_open() {
        return Ok(None);
    }
    let kind = match (payment.state, payment.failure) {
        (PaymentState::Succeeded, _) => kind_of_paid(what, &payment, repos)?,
        (_, Some(PaymentFailure::SentBack)) if !matches!(what, Moved::Dispute(_)) => {
            LineKind::Unused
        }
        _ => LineKind::Unknown,
    };
    Ok(Some(Found {
        kind,
        payment: Some(payment),
    }))
}

fn of_nothing(kind: LineKind) -> Found {
    Found {
        kind,
        payment: None,
    }
}

fn payment_of(
    of: &PaymentOf,
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
) -> Result<Option<CardPaymentRow>, DbFault> {
    if let Some(known_as) = &of.payment
        && let Some(row) = repos.card_payments().by_provider(merchant, known_as)?
    {
        return Ok(Some(row));
    }
    // The answer that names it may have been lost.
    let row = match &of.ours {
        Some(ours) => repos.card_payments().get(ours)?,
        None => None,
    };
    Ok(row.filter(|row| row.merchant == *merchant))
}

/// The line is of a payment that somebody got something for.
fn kind_of_paid(
    what: &Moved,
    payment: &CardPaymentRow,
    repos: &dyn Repos,
) -> Result<LineKind, DbFault> {
    let Moved::Refund { refund, ours, .. } = what else {
        return Ok(if matches!(what, Moved::Dispute(_)) {
            LineKind::Dispute
        } else {
            LineKind::Payment
        });
    };
    let all = repos.card_refunds().of_payment(&payment.id)?;
    let is_ours = |known_as: Option<&ProviderRefund>, id| {
        ours.as_ref() == Some(id) || (known_as.is_some() && known_as == refund.as_ref())
    };
    let mut all = all.iter();
    let known = all.find(|row| is_ours(row.provider.as_ref(), &row.id));
    // One that we let go before we knew its number was undone in the books, and went out anyway.
    let is_let_go =
        |row: &CardRefundRow| row.state == RefundState::Failed && row.provider.is_none();
    Ok(if known.is_some_and(|row| !is_let_go(row)) {
        LineKind::Refund
    } else {
        LineKind::PaidBackThere
    })
}

/// What is stored of a line. Whose the money is comes later.
fn row_of(till: &Till, seen: &MoneyMove, found: &Found) -> LineRow {
    // Amounts of two currencies cannot be added up, so a person looks at it.
    let is_strange = seen.money.currency != till.currency;
    let is_early = till.live_from.is_none_or(|from| seen.at < from);
    let kind = if is_strange {
        LineKind::Unknown
    } else if is_early && found.kind == LineKind::ProviderFee {
        // What the account cost before the books began is not in them.
        LineKind::Elsewhere
    } else {
        found.kind
    };
    let word = match &seen.what {
        Moved::Other(word) => word.clone(),
        Moved::Payment(_)
        | Moved::Refund { .. }
        | Moved::Dispute(_)
        | Moved::Payout { .. }
        | Moved::ProviderFee => None,
    };
    LineRow {
        merchant: till.keeper.id().clone(),
        known_as: seen.id.clone(),
        at: seen.at,
        line: BalanceLine {
            kind,
            amount: seen.money.amount,
            processing_fee: seen.processing_fee,
            platform_fee: seen.platform_fee,
        },
        word,
        currency: seen.money.currency,
        share: Share::default(),
        payment: found.payment.as_ref().map(|payment| payment.id.clone()),
        payout: None,
    }
}

/// Writes it down, and answers what is in the balance after it.
fn keep_one(
    till: &Till,
    (seen, found): (&MoneyMove, &Found),
    held: Share,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<Share, DbFault> {
    let mut row = row_of(till, seen, found);
    if row.currency != till.currency {
        repos.balance().add(&row)?;
        return Ok(held);
    }
    let (booked, held) = booked(&mut row, &seen.what, held, (repos, ask))?;
    row.share = booked.share;
    repos.balance().add(&row)?;
    if let Some(payment) = &found.payment {
        look_at_payment(&row, &seen.what, payment, (repos, ask))?;
    }
    let studio = studio_of(found.payment.as_ref(), repos)?;
    let what = Happened {
        merchant: &till.keeper,
        studio: studio.as_ref(),
        at: seen.at,
        source: Source {
            kind: SourceKind::BalanceLine,
            // An account may have been another merchant's before.
            id: format!("{}:{}", till.keeper.id(), seen.id.as_str()),
        },
    };
    for entry in booked.entries {
        write(repos, ask, &what, Some(entry))?;
    }
    Ok(held)
}

/// What the line does to the books, and what is in the balance after it.
fn booked(
    row: &mut LineRow,
    what: &Moved,
    held: Share,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(Booked, Share), DbFault> {
    let Moved::Payout {
        payout,
        arrives_on,
        is_return,
    } = what
    else {
        let booked = sums(book(&row.line, held))?;
        let after = held.plus(booked.share);
        return Ok((booked, after.map_err(|_| DbFault::TooLarge)?));
    };
    let before = if *is_return {
        repos.balance().payout(&row.merchant, payout)?
    } else {
        None
    };
    let first = if let Some(before) = before {
        repos.balance().payout_failed(&before.id)?;
        let first = repos.balance().line_of(&before.id)?;
        row.payout = Some(before.id);
        first
    } else {
        let new = payout_of(row, (payout, *arrives_on, *is_return), ask)?;
        repos.balance().add_payout(&new)?;
        row.payout = Some(new.id);
        None
    };
    let booked = sums(match &first {
        Some(first) => book_return(&row.line, (&first.line, first.share)),
        None if *is_return => book_unseen_return(&row.line),
        None => book(&row.line, held),
    })?;
    let after = if *is_return {
        held.plus(booked.share)
    } else {
        held.after_payout(&row.line, booked.share)
    };
    Ok((booked, after.map_err(|_| DbFault::TooLarge)?))
}

/// What a line of a payment here tells besides the books.
fn look_at_payment(
    row: &LineRow,
    what: &Moved,
    payment: &CardPaymentRow,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(), DbFault> {
    match what {
        Moved::Payment(_) => repos.balance().keep_fees(&payment.id, &row.line),
        // It came back, and the news of that may have been lost.
        Moved::Refund { .. } if row.line.amount > Cents::ZERO => {
            give_back::look_at_all(payment, repos, ask)
        }
        Moved::Dispute(_) if row.line.amount > Cents::ZERO => {
            deposits::is_owed_again(&payment.order, repos, ask)
        }
        Moved::Refund { .. }
        | Moved::Dispute(_)
        | Moved::Payout { .. }
        | Moved::ProviderFee
        | Moved::Other(_) => Ok(()),
    }
}

fn studio_of(
    payment: Option<&CardPaymentRow>,
    repos: &dyn Repos,
) -> Result<Option<Id<Studio>>, DbFault> {
    let order = match payment {
        Some(payment) => repos.orders().get(&payment.order)?,
        None => None,
    };
    Ok(order.map(|order| order.studio))
}

/// A payout that we did not know. One that came back was above zero when it left.
fn payout_of(
    row: &LineRow,
    (known_as, arrives_on, is_return): (&ProviderPayout, Date, bool),
    ask: &Ask<'_>,
) -> Result<PayoutRow, DbFault> {
    let amount = row.line.amount;
    Ok(PayoutRow {
        id: ask.new_id()?,
        merchant: row.merchant.clone(),
        known_as: known_as.clone(),
        amount: if is_return { amount } else { amount.negated() },
        arrives_on,
        has_failed: is_return,
    })
}
