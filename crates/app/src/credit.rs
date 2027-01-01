//! What a client has to spend: seeing it, giving some, and using it.

use std::iter;

use crate::lines::follows;
use crate::sales::seller_in;
use openmind_contract::credit::{
    ChangeCredit, CreditInfo, CreditMoveInfo, Credits, ListClientCredit, ListMyCredit,
};
use openmind_contract::me::Done;
use openmind_contract::problem::ProblemCode;
use openmind_contract::problem::{FieldCode, Param};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::books::{SourceKind, credit_given};
use openmind_core::business::Business;
use openmind_core::credit::CreditReason;
use openmind_core::id::{CreditMove, Id, Merchant, Payment, Person, Studio};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::books::MerchantRow;
use openmind_ports::repos::credit::CreditMoveRow;
use openmind_ports::repos::orders::OrderRow;
use openmind_ports::repos::{DomainEvent, Repos};

use crate::about;
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, RuledBy, Stop};
use crate::books::{Happened, sums, write};
use crate::form::Form;
use crate::run::require;
use crate::sales::lists::{sees_sales, sees_some_sales};
use crate::sales::shelf::is_here;
use crate::sales::{source, till_of};

/// Of one merchant.
const MOST: u32 = 50;
const LONGEST_NOTE: usize = 300;

/// More than there is cannot go.
fn too_much(field: &str, left: Cents) -> Stop {
    let mut refusal = Refusal::wrong(field);
    let most = Param::Number(left.get());
    refusal.params.insert("most_cents".to_owned(), most);
    refusal.into()
}

pub fn add(row: &CreditMoveRow, repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    repos.credit().add(row)?;
    let person = row.person.clone();
    let event = DomainEvent::CreditChanged { person };
    Ok(repos.events().add(&event, ask.actor, ask.now)?)
}

/// Notes that an order was paid with credit, or that some of that came back. The books know it from
/// the payment or the refund.
pub fn moves_with(
    order: &OrderRow,
    payment: &Id<Payment>,
    (amount, reason): (Cents, CreditReason),
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    let field = match reason {
        CreditReason::Refund => "back_to",
        CreditReason::Spent
        | CreditReason::Given
        | CreditReason::GiftCard
        | CreditReason::Import
        | CreditReason::Referral => "payments.with",
    };
    // Nobody knows whose it would be.
    let person = order.buyer.clone().ok_or_else(|| Refusal::wrong(field))?;
    if follows(Business::Classes, &order.merchant, repos)? {
        return Err(ProblemCode::NotLive.into());
    }
    let left = repos.credit().left(&person, &order.merchant)?;
    if amount.negated() > left {
        return Err(too_much("payments.amount", left));
    }
    let row = CreditMoveRow {
        id: ask.new_id()?,
        merchant: order.merchant.clone(),
        person,
        amount,
        reason,
        payment: Some(payment.clone()),
        note: None,
        by: ask.person().ok().cloned(),
        at: ask.now,
    };
    add(&row, repos, ask)
}

/// Whoever gets something, and who may book for them.
pub fn gains<'a>(
    people: impl Iterator<Item = &'a Id<Person>>,
    repos: &dyn Repos,
) -> Result<Vec<Id<Person>>, Stop> {
    let mut all = Vec::new();
    for person in people {
        all.extend(about::of_owner(Some(person.clone()), repos)?.guardians);
        all.push(person.clone());
    }
    Ok(all)
}

/// Whether an owner or an admin asks.
pub fn administers(ask: &Ask<'_>) -> bool {
    let administers = Need::Can(Permission::RolesEdit, Scope::Company);
    ask.actor.meets(&administers).is_ok()
}

/// Nobody but an owner or an admin gives money to themselves, or to someone they book for.
pub fn is_for_others(gains: &[Id<Person>], ask: &Ask<'_>) -> Result<(), Stop> {
    if administers(ask) || !gains.contains(ask.person()?) {
        return Ok(());
    }
    Err(ProblemCode::NotAllowed.into())
}

/// The studios of one merchant.
pub fn studios_of(merchant: &Id<Merchant>, repos: &dyn Repos) -> Result<Vec<Id<Studio>>, DbFault> {
    let mut own = Vec::new();
    for studio in repos.places().studios()? {
        let rules = repos.places().rules(&studio.id)?;
        if rules.is_some_and(|rules| rules.merchant == *merchant) {
            own.push(studio.id);
        }
    }
    Ok(own)
}

/// Credit that nobody paid for.
#[derive(Debug)]
pub struct Gift<'a> {
    pub merchant: &'a Id<Merchant>,
    pub studio: &'a Id<Studio>,
    pub person: &'a Id<Person>,
    pub amount: Cents,
    pub reason: CreditReason,
    pub note: Option<String>,
}

/// Gives it, or takes some back. In the books it is a cost.
pub fn give(
    gift: Gift<'_>,
    books: &KeepsBooks,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<Id<CreditMove>, Stop> {
    let row = CreditMoveRow {
        id: ask.new_id()?,
        merchant: gift.merchant.clone(),
        person: gift.person.clone(),
        amount: gift.amount,
        reason: gift.reason,
        payment: None,
        note: gift.note,
        by: ask.person().ok().cloned(),
        at: ask.now,
    };
    let what = Happened {
        merchant: books,
        studio: Some(gift.studio),
        at: ask.now,
        source: source(SourceKind::CreditMove, row.id.as_str()),
    };
    write(repos, ask, &what, sums(credit_given(gift.amount))?)?;
    add(&row, repos, ask)?;
    Ok(row.id)
}

/// Whether staff see it, who also see what they wrote.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seen {
    ByStaff,
    ByClient,
}

fn shown(
    person: &Id<Person>,
    merchant: MerchantRow,
    seen: Seen,
    repos: &dyn Repos,
) -> Result<Option<CreditInfo>, Stop> {
    let moves = repos.credit().moves(person, &merchant.id, MOST)?;
    if moves.is_empty() {
        return Ok(None);
    }
    let moves = moves.into_iter().map(|row| CreditMoveInfo {
        amount: row.amount,
        reason: row.reason,
        note: row.note.filter(|_| seen == Seen::ByStaff),
        at: row.at,
    });
    Ok(Some(CreditInfo {
        left: repos.credit().left(person, &merchant.id)?,
        stopped: repos.credit().stopped(person, &merchant.id)?,
        followed: merchant.lines.follows(Business::Classes),
        studio_ids: studios_of(&merchant.id, repos)?,
        merchant_id: merchant.id,
        merchant_name: merchant.name,
        currency: merchant.currency.to_string(),
        time_zone: merchant.zone.name().to_owned(),
        moves: moves.collect(),
    }))
}

impl Query for ListClientCredit {
    type Answer = Credits;
    const FACTS: Facts = Facts {
        name: "list_client_credit",
        path: "/api/v1/people/credit",
        title: "The credit of a client",
        description: "What a client has to spend, at each merchant, and how it came and went.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadMoney),
    };

    fn example() -> Self {
        Self {
            person_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        sees_some_sales()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Credits, Stop> {
        let mut items = Vec::new();
        for merchant in repos.books().merchants()? {
            // At another merchant it may be none of the caller's business.
            let studios = studios_of(&merchant.id, repos)?;
            let mut studios = studios.iter();
            if studios.any(|id| require(ask.actor, &sees_sales(id)).is_ok()) {
                items.extend(shown(&self.person_id, merchant, Seen::ByStaff, repos)?);
            }
        }
        Ok(Credits { items })
    }
}

impl Query for ListMyCredit {
    type Answer = Credits;
    const FACTS: Facts = Facts {
        name: "list_my_credit",
        path: "/api/v1/me/credit",
        title: "My credit",
        description: "What the person who asks has to spend, at each merchant, and how it came and went.",
        from: CalledFrom::StudioSites,
        // No consent text of a program names what someone has.
        scope: None,
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::SignedIn
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Credits, Stop> {
        let person = ask.person()?;
        let mut items = Vec::new();
        for merchant in repos.books().merchants()? {
            items.extend(shown(person, merchant, Seen::ByClient, repos)?);
        }
        Ok(Credits { items })
    }
}

impl Command for ChangeCredit {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "change_credit",
        path: "/api/v1/money/credit",
        title: "Give a client credit",
        description: "Gives a client credit for nothing, such as for a bad day, or takes some back. They can spend it at the studios of the same merchant. In the books it is a cost. It never becomes money again. Only an owner or an admin gives some to themselves. To pay back something that was bought, use a refund.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Money;

    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            person_id: Id::example(1),
            amount: Cents::ZERO,
            note: "The heating did not work".to_owned(),
        }
    }

    fn needs(&self) -> Need {
        let there = Scope::Studio(self.studio_id.clone());
        Need::Strong(Box::new(Need::Can(Permission::MoneyRefund, there)))
    }

    fn about(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        let mut about = About::at(Scope::Studio(self.studio_id.clone()));
        if self.amount > Cents::ZERO {
            about.gains = gains(iter::once(&self.person_id), repos)?;
        }
        Ok(about)
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let (merchant, _) = till_of(&self.studio_id, repos)?;
        let (merchant, live) = seller_in(Business::Classes, &merchant.id, repos)?;
        let mut form = Form::default();
        let note = form.text("note", &self.note, LONGEST_NOTE);
        form.check("amount", self.amount != Cents::ZERO);
        form.finish()?;
        if !is_here(&self.person_id, repos)? {
            return Err(Refusal::fields(&[("person_id", FieldCode::WrongForm)]).into());
        }
        if self.amount > Cents::ZERO {
            is_for_others(&gains(iter::once(&self.person_id), repos)?, ask)?;
        }
        // Also what stands still, so that what a bank took back for good can be written off.
        let left = repos.credit().owed(&self.person_id, &merchant.id)?;
        if self.amount.negated() > left {
            return Err(too_much("amount", left));
        }
        let gift = Gift {
            merchant: &merchant.id,
            studio: &self.studio_id,
            person: &self.person_id,
            amount: self.amount,
            reason: CreditReason::Given,
            note: Some(note),
        };
        give(gift, &KeepsBooks::from(&live), repos, ask)?;
        Ok(Done {})
    }
}
