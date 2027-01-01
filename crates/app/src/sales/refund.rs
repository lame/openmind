//! Money that goes back to the client, and what becomes of the pass. By card, Stripe carries it
//! out. For the rest, staff did it, and it is noted.

use openmind_contract::problem::{Param, ProblemCode};
use openmind_contract::sales::{RefundOrder, Refunded};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::books::{EntryKind, RefundParts, SoldAs, SourceKind, Tender, refund};
use openmind_core::credit::CreditReason;
use openmind_core::id::{Id, Order, Pass, Person};
use openmind_core::money::Cents;
use openmind_core::order::{
    AfterRefund, BackTo, Fulfilment, OrderEvent, RefundRefusal, RefundableLine, refund_line,
};
use openmind_core::pass::PassState;
use openmind_core::payment::RefundState;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::card_refunds::CardRefundRow;
use openmind_ports::repos::orders::{OrderRow, PaymentRow, RefundRow, SoldLine};
use openmind_ports::repos::{DomainEvent, Repos};

use super::lists::{info, paid_with};
use super::{goods, moves, source};
use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, RuledBy, Stop};
use crate::books::{Happened, call_off, keeper, sums, write};
use crate::card_accounts::account_of;
use crate::checkout::give_back::follow;
use crate::courses::joining::end_with_pass;
use crate::credit::{administers, gains, is_for_others, moves_with};
use crate::form::Form;
use crate::gift_cards;
use crate::memberships;
use crate::passes::worth::bring_up_to_date;
use crate::run::require;
use crate::telling::receipts;

pub const CANCELLED: &str = "The session was cancelled";

/// At most this much can go back.
fn too_much(most: Cents) -> Stop {
    let mut refusal = Refusal::wrong("amount");
    let most = Param::Number(most.get());
    refusal.params.insert("most_cents".to_owned(), most);
    refusal.into()
}

fn refused(why: RefundRefusal) -> Stop {
    match why {
        RefundRefusal::NotAboveZero | RefundRefusal::Amount(_) => Refusal::wrong("amount").into(),
        RefundRefusal::MoreThanPaid { most } => too_much(most),
    }
}

/// What the client has still to get from this line.
fn unearned(line: &SoldLine, repos: &dyn Repos) -> Result<Cents, DbFault> {
    let pass = match &line.pass {
        Some(pass) => repos.passes().get(pass)?,
        None => None,
    };
    Ok(pass.map_or(Cents::ZERO, |pass| pass.facts.value_left))
}

/// Takes from the pass what was paid back for it, and ends it if that was the deal. What is left on
/// a pass that ended becomes income in the same way as when staff end it, so a later refund can
/// still take from it.
fn shrink(
    pass: &Id<Pass>,
    parts: &RefundParts,
    after: AfterRefund,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    repos.passes().lower_value(pass, parts.unearned)?;
    if after == AfterRefund::Ends {
        return end(pass, repos, ask);
    }
    Ok(bring_up_to_date(pass, repos, ask)?)
}

fn end(pass: &Id<Pass>, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    repos.passes().set_state(pass, PassState::Void)?;
    end_with_pass(pass, repos, ask)?;
    Ok(bring_up_to_date(pass, repos, ask)?)
}

/// The line it is about, or `None` for the tip.
fn line_of(
    wanted: &RefundOrder,
    order: &OrderRow,
    repos: &dyn Repos,
) -> Result<Option<SoldLine>, Stop> {
    let Some(id) = &wanted.order_line_id else {
        return Ok(None);
    };
    let mut lines = repos.orders().lines(&order.id)?.into_iter();
    let line = lines.find(|one| one.line.id == *id);
    Ok(Some(line.ok_or(ProblemCode::NotFound)?))
}

fn check_tip(wanted: &RefundOrder, order: &OrderRow, repos: &dyn Repos) -> Result<(), Stop> {
    let back = repos.orders().tip_refunded(&order.id)?;
    let most = order.tip.minus(back).map_err(|_| DbFault::TooLarge)?;
    if wanted.amount <= Cents::ZERO {
        return Err(Refusal::wrong("amount").into());
    }
    if wanted.amount > most {
        return Err(too_much(most));
    }
    Ok(())
}

fn facts(line: &SoldLine, sold: SoldAs, unearned: Cents) -> RefundableLine {
    RefundableLine {
        sold,
        paid: line.line.total,
        tax: line.line.tax,
        refunded: line.refunded,
        tax_refunded: line.tax_refunded,
        unearned,
    }
}

/// A period of a membership is earned by the day. What is not earned yet goes back first when the
/// membership ends with it, and then the rest of the period is income.
fn take_back_membership(
    wanted: &RefundOrder,
    line: &SoldLine,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<RefundParts, Stop> {
    let period = repos.memberships().period_of(&line.line.id)?;
    let mut period = period.ok_or(ProblemCode::NotFound)?;
    let less = |from: Cents, by: Cents| from.minus(by).map_err(|_| DbFault::TooLarge);
    let unearned = less(period.amount, period.earned)?;
    let facts = facts(line, SoldAs::Memberships, unearned);
    let parts = refund_line(&facts, wanted.amount, wanted.after).map_err(refused)?;
    period.amount = less(less(period.amount, parts.unearned)?, parts.earned)?;
    period.earned = less(period.earned, parts.earned)?;
    repos.memberships().change_period(&period)?;
    if wanted.after == AfterRefund::Ends {
        memberships::end_with_refund(&period.membership, repos, ask)?;
    }
    Ok(parts)
}

/// How the amount is split, and what that does to the pass. `most` can still go back from the
/// payment.
fn take_back(
    wanted: &RefundOrder,
    line: &SoldLine,
    most: Cents,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<RefundParts, Stop> {
    if line.line.gives == Fulfilment::Membership {
        return take_back_membership(wanted, line, repos, ask);
    }
    if line.line.gives == Fulfilment::GiftCard {
        return gift_cards::take_back(line, wanted.amount, most, repos, ask);
    }
    let goods = goods(std::slice::from_ref(line), repos)?;
    let (sold, _) = *goods.first().ok_or(ProblemCode::NotFound)?;
    let facts = facts(line, sold, unearned(line, repos)?);
    let Some(pass) = &line.pass else {
        return refund_line(&facts, wanted.amount, AfterRefund::Keeps).map_err(refused);
    };
    if wanted.after == AfterRefund::Ends && repos.passes().is_held(pass, ask.now)? {
        return Err(ProblemCode::InUse.into());
    }
    let parts = refund_line(&facts, wanted.amount, wanted.after).map_err(refused)?;
    shrink(pass, &parts, wanted.after, repos, ask)?;
    Ok(parts)
}

/// What of it is still with the studio: neither paid back, here or at Stripe, nor taken back by a
/// bank.
fn left(payment: &PaymentRow) -> Result<Cents, DbFault> {
    let left = payment.amount.minus(payment.refunded);
    let left = left.and_then(|left| left.minus(payment.taken_back));
    let left = left.and_then(|left| left.minus(payment.paid_back_there));
    // What went back first and was taken back then is more than there was.
    Ok(left.map_err(|_| DbFault::TooLarge)?.max(Cents::ZERO))
}

/// Who has something from paying an order back: who bought it, and for whom.
fn gains_of(order: &OrderRow, repos: &dyn Repos) -> Result<Vec<Id<Person>>, Stop> {
    let lines = repos.orders().lines(&order.id)?.into_iter();
    let people: Vec<_> = lines
        .filter_map(|sold| sold.line.for_person)
        .chain(order.buyer.clone())
        .collect();
    gains(people.iter(), repos)
}

/// Nobody but an owner or an admin pays back what they bought, or what was bought for them.
pub fn not_for_oneself(order: &OrderRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    is_for_others(&gains_of(order, repos)?, ask)
}

/// An order whose money goes back, for the studio that sold it.
pub fn of_refund(order: &Id<Order>, repos: &dyn Repos) -> Result<About, Stop> {
    let mut about = about::of_order(order, repos)?;
    if let Some(order) = repos.orders().get(order)? {
        about.gains = gains_of(&order, repos)?;
    }
    Ok(about)
}

fn payment_of(
    wanted: &RefundOrder,
    order: &OrderRow,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<PaymentRow, Stop> {
    let payment = paid_with(order, &wanted.payment_id, repos)?;
    let payment = payment.ok_or(ProblemCode::NotFound)?;
    let most = left(&payment)?;
    if wanted.amount > most {
        return Err(too_much(most));
    }
    if wanted.back_to == BackTo::Cash && !may_be_cash(payment.tender, ask) {
        return Err(Refusal::wrong("back_to").into());
    }
    Ok(payment)
}

/// Credit can be given for nothing, so it never becomes money. Of what was only noted, nobody here
/// saw the money, so it takes an owner or an admin to hand some out for it.
fn may_be_cash(paid: Tender, ask: &Ask<'_>) -> bool {
    match paid {
        Tender::Credit | Tender::GiftCard => false,
        Tender::Check | Tender::External => administers(ask),
        Tender::Card | Tender::Cash | Tender::Bank => true,
    }
}

/// Whether anything of it is still with the studio.
fn event(order: &OrderRow, repos: &dyn Repos) -> Result<OrderEvent, DbFault> {
    let payments = repos.orders().payments(&order.id)?;
    let is_none_back = payments.iter().all(|one| one.refunded == Cents::ZERO);
    let is_all_back = payments.iter().all(|one| one.refunded == one.amount);
    Ok(match (is_none_back, is_all_back) {
        (true, _) => OrderEvent::NothingRefunded,
        (false, true) => OrderEvent::RefundedInFull,
        (false, false) => OrderEvent::RefundedInPart,
    })
}

/// `Starting` when Stripe has to pay it back. What went back in another way is over.
fn first_state(
    wanted: &RefundOrder,
    order: &OrderRow,
    repos: &dyn Repos,
) -> Result<RefundState, Stop> {
    let is_by_card = wanted.back_to == BackTo::Original
        && repos.card_payments().get(&wanted.payment_id)?.is_some();
    if !is_by_card {
        return Ok(RefundState::Succeeded);
    }
    let account = account_of(&order.merchant, repos)?;
    account
        .filter(|account| account.state.takes_cards())
        .ok_or(ProblemCode::NoCards)?;
    Ok(RefundState::Starting)
}

/// The entry of a refund in the books.
fn note(
    row: &RefundRow,
    tender: Tender,
    what: &Happened<'_>,
    (repos, ask): (&dyn Repos, &Ask<'_>),
) -> Result<(), DbFault> {
    let tips = if row.parts.is_none() {
        row.amount
    } else {
        Cents::ZERO
    };
    let entry = sums(refund(row.parts.as_slice(), tips, tender))?;
    write(repos, ask, what, entry)
}

/// Gives the pass or the period its worth again. It does not begin again if it ended: then what
/// came back is income, and the next refund takes from that.
fn worth_again(
    row: &CardRefundRow,
    line: &SoldLine,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    if line.line.gives == Fulfilment::Membership {
        return memberships::worth_again(&line.line.id, (row.unearned, row.earned), repos, ask);
    }
    if line.line.gives == Fulfilment::GiftCard {
        return Ok(gift_cards::is_good_again(line, repos, ask)?);
    }
    let Some(pass) = &line.pass else {
        return Ok(());
    };
    repos.passes().lower_value(pass, row.unearned.negated())?;
    Ok(bring_up_to_date(pass, repos, ask)?)
}

/// The money of a refund did not arrive, so the studio has it still. The books say so from today,
/// and staff can pay it back in another way.
pub fn undo(row: &CardRefundRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    let payment = repos.card_payments().get(&row.payment)?;
    let payment = payment.ok_or(ProblemCode::NotFound)?;
    let order = repos.orders().get(&payment.order)?;
    let mut order = order.ok_or(ProblemCode::NotFound)?;
    let books = keeper(repos, &order.merchant)?.ok_or(ProblemCode::NotLive)?;
    let what = Happened {
        merchant: &books,
        studio: Some(&order.studio),
        at: ask.now,
        source: source(SourceKind::Refund, row.id.as_str()),
    };
    call_off(repos, ask, &what, EntryKind::Refund)?;
    let mut lines = repos.orders().lines(&order.id)?.into_iter();
    if let Some(line) = lines.find(|one| Some(&one.line.id) == row.line.as_ref()) {
        worth_again(row, &line, repos, ask)?;
    }
    let event = event(&order, repos)?;
    moves(&mut order, event, repos)?;
    repos.referrals().wait_again(&order.id)?;
    let failed = DomainEvent::RefundFailed {
        order: order.id,
        refund: row.id.clone(),
    };
    Ok(repos.events().add(&failed, ask.actor, ask.now)?)
}

/// Pays it back as wanted, and notes it in the books.
fn carry_out(
    wanted: &RefundOrder,
    mut order: OrderRow,
    reason: String,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Refunded, Stop> {
    // A pause stops new payments. What a client is owed goes back all the same.
    let books = keeper(repos, &order.merchant)?.ok_or(ProblemCode::NotLive)?;
    let payment = payment_of(wanted, &order, repos, ask)?;
    let state = first_state(wanted, &order, repos)?;
    let line = line_of(wanted, &order, repos)?;
    let parts = if let Some(line) = &line {
        Some(take_back(wanted, line, left(&payment)?, repos, ask)?)
    } else {
        check_tip(wanted, &order, repos)?;
        None
    };
    let row = RefundRow {
        id: ask.new_id()?,
        payment: payment.id,
        line: wanted.order_line_id.clone(),
        amount: wanted.amount,
        back_to: wanted.back_to,
        parts,
        reason,
        by: ask.person().ok().cloned(),
        state,
    };
    repos.orders().add_refund(&row, ask.now)?;
    let what = Happened {
        merchant: &books,
        studio: Some(&order.studio),
        at: ask.now,
        source: source(SourceKind::Refund, row.id.as_str()),
    };
    let tender = wanted.back_to.tender(payment.tender);
    note(&row, tender, &what, (repos, ask))?;
    if tender == Tender::Credit {
        let back = (wanted.amount, CreditReason::Refund);
        moves_with(&order, &row.payment, back, repos, ask)?;
    }
    if state == RefundState::Starting {
        follow(&row.id, 0, ask.now, repos, ask)?;
    } else {
        receipts::plan(&order, Some(&row.id), repos, ask)?;
    }
    let event = event(&order, repos)?;
    moves(&mut order, event, repos)?;
    let back = DomainEvent::OrderRefunded {
        order: order.id.clone(),
        refund: row.id.clone(),
    };
    repos.events().add(&back, ask.actor, ask.now)?;
    Ok(Refunded {
        refund_id: row.id,
        order: info(order, repos, ask.now)?,
    })
}

/// Pays back all that is left of an order for one thing: to the card, or as credit if it was paid in
/// another way or no card can be reached. Its pass ends, also if the studio has nothing of the money
/// any more.
pub fn all_back(
    order: &OrderRow,
    reason: &str,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let line = repos.orders().lines(&order.id)?.pop();
    let (line, pass) = line.map_or((None, None), |line| (Some(line.line.id), line.pass));
    let account = account_of(&order.merchant, repos)?;
    let reaches_cards = account.is_some_and(|account| account.state.takes_cards());
    for payment in repos.orders().payments(&order.id)? {
        let amount = left(&payment)?;
        if amount <= Cents::ZERO {
            continue;
        }
        let is_card = repos.card_payments().get(&payment.id)?.is_some();
        let wanted = RefundOrder {
            order_id: order.id.clone(),
            order_line_id: line.clone(),
            payment_id: payment.id,
            amount,
            back_to: if is_card && reaches_cards {
                BackTo::Original
            } else {
                BackTo::Credit
            },
            after: AfterRefund::Ends,
            reason: reason.into(),
        };
        let order = repos
            .orders()
            .get(&order.id)?
            .ok_or(ProblemCode::NotFound)?;
        carry_out(&wanted, order, reason.to_owned(), repos, ask)?;
    }
    if let Some(pass) = pass {
        let row = repos.passes().get(&pass)?;
        let is_open = row.is_some_and(|row| row.facts.state != PassState::Void);
        if is_open && !repos.passes().is_held(&pass, ask.now)? {
            end(&pass, repos, ask)?;
        }
    }
    Ok(())
}

impl Command for RefundOrder {
    type Done = Refunded;
    const FACTS: Facts = Facts {
        name: "refund_order",
        path: "/api/v1/money/refund",
        title: "Pay money back",
        description: "Pays back some or all of the money for one thing, or of a tip. If it was paid by card, Stripe sends it to that card, which may take days. It can also become credit, which the client spends here later. Money in any other way has to be given by hand, and this notes it. What was paid with credit goes back only as credit, and what the bank of the client took back, or what was paid back in Stripe's own pages, does not go back again. Only an owner or an admin pays back what they bought themselves. A client who keeps the pass has a cheaper one. If the pass ends, no coming booking may use it. A gift card that nobody used ends, and all that the payment paid for it goes back.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
            order_line_id: Some(Id::example(1)),
            payment_id: Id::example(1),
            amount: Cents::ZERO,
            back_to: BackTo::Original,
            after: AfterRefund::Ends,
            reason: "Moved away".into(),
        }
    }

    fn needs(&self) -> Need {
        let refunds = Need::CanSomewhere(Permission::MoneyRefund);
        Need::Strong(Box::new(refunds))
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        of_refund(&self.order_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Refunded, Stop> {
        let order = repos.orders().get(&self.order_id)?;
        let order = order.ok_or(ProblemCode::NotFound)?;
        let there = Scope::Studio(order.studio.clone());
        require(ask.actor, &Need::Can(Permission::MoneyRefund, there))?;
        not_for_oneself(&order, repos, ask)?;
        let mut form = Form::default();
        let reason = form.words("reason", &self.reason);
        form.finish()?;
        carry_out(self, order, reason, repos, ask)
    }
}
