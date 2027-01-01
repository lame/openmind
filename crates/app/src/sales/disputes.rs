//! Payments that the bank of a client took back. What they paid for stands still by itself, as the
//! view `stopped_payments` says. Here staff let it count again.

use openmind_contract::problem::ProblemCode;
use openmind_contract::sales::{OrderInfo, SettleDispute};
use openmind_core::access::{Need, Permission, Scope};
use openmind_core::id::Id;
use openmind_ports::decide::About;
use openmind_ports::repos::orders::SettledDispute;
use openmind_ports::repos::{DomainEvent, Repos};

use super::lists::{info, paid_with};
use super::refund::{LONGEST_REASON, not_for_oneself, of_refund};
use crate::action::{Ask, CalledFrom, Command, Facts, Risk, RuledBy, Stop};
use crate::form::Form;
use crate::run::require;

impl Command for SettleDispute {
    type Done = OrderInfo;
    const FACTS: Facts = Facts {
        name: "settle_dispute",
        path: "/api/v1/money/dispute/settle",
        title: "Let a disputed sale count again",
        description: "For a payment that the bank of a client took back, when the client settled it with the studio in another way. The pass, gift card or credit that it paid for is good again. It moves no money, and stops again if the bank takes back more. If the bank gives the money back, that happens by itself.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            order_id: Id::example(1),
            payment_id: Id::example(1),
            reason: "Paid in cash".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        let refunds = Need::CanSomewhere(Permission::MoneyRefund);
        Need::Strong(Box::new(refunds))
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        of_refund(&self.order_id, repos)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<OrderInfo, Stop> {
        let order = repos.orders().get(&self.order_id)?;
        let order = order.ok_or(ProblemCode::NotFound)?;
        let there = Scope::Studio(order.studio.clone());
        require(ask.actor, &Need::Can(Permission::MoneyRefund, there))?;
        not_for_oneself(&order, repos, ask)?;
        let mut form = Form::default();
        let reason = form.text("reason", &self.reason, LONGEST_REASON);
        form.finish()?;
        let payment = paid_with(&order, &self.payment_id, repos)?;
        let payment = payment.ok_or(ProblemCode::NotFound)?;
        if !payment.stopped {
            return Err(ProblemCode::WrongMoment.into());
        }
        let settled = SettledDispute {
            payment: payment.id,
            reason,
            by: ask.person()?.clone(),
        };
        repos.orders().settle_dispute(&settled, ask.now)?;
        let event = DomainEvent::DisputeSettled {
            order: order.id.clone(),
            payment: settled.payment,
        };
        repos.events().add(&event, ask.actor, ask.now)?;
        info(order, repos, ask.now)
    }
}
