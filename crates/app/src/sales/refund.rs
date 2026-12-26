//! Money that goes back to the client, and what becomes of the pass.

use openmind_contract::problem::{Param, ProblemCode};
use openmind_contract::sales::{RefundOrder, Refunded};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::books::{RefundParts, SoldAs, SourceKind, refund};
use openmind_core::id::{Id, Pass};
use openmind_core::money::Cents;
use openmind_core::order::{
    AfterRefund, BackTo, Fulfilment, OrderEvent, RefundRefusal, RefundableLine, refund_line,
};
use openmind_core::pass::PassState;
use openmind_ports::database::DbFault;
use openmind_ports::repos::orders::{OrderRow, PaymentRow, RefundRow, SoldLine};
use openmind_ports::repos::{DomainEvent, Repos};

use super::lists::{info, paid_with};
use super::{goods, moves, source};
use crate::action::{Ask, CalledFrom, Command, Facts, Refusal, Risk, Stop};
use crate::books::{Happened, keeper, sums, write};
use crate::courses::joining::end_with_pass;
use crate::form::Form;
use crate::memberships;
use crate::passes::worth::bring_up_to_date;
use crate::run::require;

const LONGEST_REASON: usize = 300;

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
        repos.passes().set_state(pass, PassState::Void)?;
        end_with_pass(pass, repos, ask)?;
    }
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

/// How the amount is split, and what that does to the pass.
fn take_back(
    wanted: &RefundOrder,
    line: &SoldLine,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<RefundParts, Stop> {
    if line.line.gives == Fulfilment::Membership {
        return take_back_membership(wanted, line, repos, ask);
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

fn payment_of(
    wanted: &RefundOrder,
    order: &OrderRow,
    repos: &dyn Repos,
) -> Result<PaymentRow, Stop> {
    let payment = paid_with(order, &wanted.payment_id, repos)?;
    let payment = payment.ok_or(ProblemCode::NotFound)?;
    let most = payment.amount.minus(payment.refunded);
    let most = most.map_err(|_| DbFault::TooLarge)?;
    if wanted.amount > most {
        return Err(too_much(most));
    }
    Ok(payment)
}

/// Whether anything of it is still with the studio.
fn event(order: &OrderRow, repos: &dyn Repos) -> Result<OrderEvent, DbFault> {
    let payments = repos.orders().payments(&order.id)?;
    let is_all_back = payments.iter().all(|one| one.refunded == one.amount);
    Ok(if is_all_back {
        OrderEvent::RefundedInFull
    } else {
        OrderEvent::RefundedInPart
    })
}

impl Command for RefundOrder {
    type Done = Refunded;
    const FACTS: Facts = Facts {
        name: "refund_order",
        path: "/api/v1/money/refund",
        title: "Pay money back",
        description: "Notes that some or all of the money for one thing, or of a tip, went back to the client. A client who keeps the pass has a cheaper one. If the pass ends, no coming booking may use it.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
            order_line_id: Some(Id::example(1)),
            payment_id: Id::example(1),
            amount: Cents::ZERO,
            back_to: BackTo::Original,
            after: AfterRefund::Ends,
            reason: "Moved away".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        let refunds = Need::CanSomewhere(Permission::MoneyRefund);
        Need::Strong(Box::new(refunds))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Refunded, Stop> {
        let order = repos.orders().get(&self.order_id)?;
        let mut order = order.ok_or(ProblemCode::NotFound)?;
        let there = Scope::Studio(order.studio.clone());
        require(ask.actor, &Need::Can(Permission::MoneyRefund, there))?;
        // The money went back already, so it is noted in a pause as well.
        let books = keeper(repos, &order.merchant)?.ok_or(ProblemCode::NotLive)?;
        let mut form = Form::default();
        let reason = form.text("reason", &self.reason, LONGEST_REASON);
        form.finish()?;
        let payment = payment_of(self, &order, repos)?;
        let line = line_of(self, &order, repos)?;
        let parts = if let Some(line) = &line {
            Some(take_back(self, line, repos, ask)?)
        } else {
            check_tip(self, &order, repos)?;
            None
        };
        let row = RefundRow {
            id: ask.new_id()?,
            payment: payment.id,
            line: self.order_line_id.clone(),
            amount: self.amount,
            back_to: self.back_to,
            parts,
            reason,
            by: ask.person().ok().cloned(),
        };
        repos.orders().add_refund(&row, ask.now)?;
        let tips = if parts.is_none() {
            self.amount
        } else {
            Cents::ZERO
        };
        let tender = self.back_to.tender(payment.tender);
        let entry = sums(refund(parts.as_slice(), tips, tender))?;
        let what = Happened {
            merchant: &books,
            studio: Some(&order.studio),
            at: ask.now,
            source: source(SourceKind::Refund, row.id.as_str()),
        };
        write(repos, ask, &what, entry)?;
        let event = event(&order, repos)?;
        moves(&mut order, event, repos)?;
        let refund = row.id.clone();
        let order_id = order.id.clone();
        let back = DomainEvent::OrderRefunded {
            order: order_id,
            refund,
        };
        repos.events().add(&back, ask.actor, ask.now)?;
        Ok(Refunded {
            refund_id: row.id,
            order: info(order, repos)?,
        })
    }
}
