//! Money that came too late to give anything for it. It goes back by itself, and staff see what is
//! still here.

use jiff::SignedDuration;
use openmind_contract::checkout::{ListUnusedMoney, NoteMoneyReturned, UnusedMoney, UnusedPayment};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, Payment};
use openmind_core::payment::{PaymentFailure, RefundState};
use openmind_core::sign_in::after;
use openmind_ports::decide::About;
use openmind_ports::repos::Repos;
use openmind_ports::repos::card_payments::CardPaymentRow;
use openmind_ports::repos::card_refunds::CardRefundRow;

use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, RuledBy, Stop};
use crate::form::Form;
use crate::run::require;
use crate::sales::lists::{info, sees_sales};

const MOST: u32 = 50;
const LONGEST_REASON: usize = 300;
/// A try so close may be under way by the time this is written.
const ABOUT_TO_GO: SignedDuration = SignedDuration::from_mins(1);

impl Query for ListUnusedMoney {
    type Answer = UnusedMoney;
    const FACTS: Facts = Facts {
        name: "list_unused_money",
        path: "/api/v1/money/unused",
        title: "Money that has to go back",
        description: "Payments by card that came too late to give anything for them, and are not back at the client yet. They go back by themselves. One that stays needs a look at Stripe.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_sales(&self.studio_id)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<UnusedMoney, Stop> {
        let mut items = Vec::new();
        for row in repos.card_refunds().unused_money(&self.studio_id, MOST)? {
            let order = repos.orders().get(&row.order)?;
            items.push(UnusedPayment {
                payment_id: row.payment,
                order: info(order.ok_or(ProblemCode::NotFound)?, repos, ask.now)?,
                amount: row.amount,
                state: row.state,
                since: row.since,
            });
        }
        Ok(UnusedMoney { items })
    }
}

/// A payment that came too late.
fn sent_back(payment: &Id<Payment>, repos: &dyn Repos) -> Result<Option<CardPaymentRow>, Stop> {
    let row = repos.card_payments().get(payment)?;
    Ok(row.filter(|row| row.failure == Some(PaymentFailure::SentBack)))
}

impl Command for NoteMoneyReturned {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "note_money_returned",
        path: "/api/v1/money/unused/returned",
        title: "Note that money went back",
        description: "Says that a payment which came too late went back in another way, at Stripe itself or by hand. It is not sent back again. It does not move any money.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            payment_id: Id::example(1),
            reason: "Refunded in the Stripe dashboard".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        let refunds = Need::CanSomewhere(Permission::MoneyRefund);
        Need::Strong(Box::new(refunds))
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        match sent_back(&self.payment_id, repos)? {
            Some(payment) => about::of_order(&payment.order, repos),
            None => Ok(About::default()),
        }
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let payment = sent_back(&self.payment_id, repos)?;
        let payment = payment.ok_or(ProblemCode::NotFound)?;
        let order = repos.orders().get(&payment.order)?;
        let order = order.ok_or(ProblemCode::NotFound)?;
        let there = Scope::Studio(order.studio);
        require(ask.actor, &Need::Can(Permission::MoneyRefund, there))?;
        let mut form = Form::default();
        let reason = form.text("reason", &self.reason, LONGEST_REASON);
        form.finish()?;
        let mut tries = repos.card_refunds().of_payment(&payment.id)?;
        let mut last = tries.pop().ok_or(ProblemCode::NotFound)?;
        // One that was sent may still arrive, and then the client would have it twice.
        let soon = after(ask.now, ABOUT_TO_GO);
        let is_waiting = last.state == RefundState::Starting && last.created_at > soon;
        if !is_waiting && last.state != RefundState::Failed {
            return Err(ProblemCode::WrongMoment.into());
        }
        last.state = RefundState::Failed;
        repos.card_refunds().change(&last)?;
        let noted = CardRefundRow {
            id: ask.new_id()?,
            state: RefundState::Succeeded,
            created_at: ask.now,
            provider: None,
            ..last
        };
        repos
            .card_refunds()
            .add_unused(&noted, &reason, ask.person().ok())?;
        Ok(Done {})
    }
}
