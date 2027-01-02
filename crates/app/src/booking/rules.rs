//! What a studio decides about bookings, and the day it starts to take them.

use openmind_contract::bookings::{BookingRules, GetBookingRules, GoLive, SetBookingRules};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_core::access::{ApiScope, Need, Permission, Scope};
use openmind_core::booking::policy::{BookingPolicy, FeeReason, WithoutPass};
use openmind_core::id::{Id, Merchant};
use openmind_core::import::plan::ImportState;
use openmind_core::merchant::MerchantState;
use openmind_ports::repos::imports::ImportRow;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{DomainEvent, Repos};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Refusal, Risk, Stop};
use crate::bills::merchant_of;
use crate::books::merchant;
use crate::card_accounts::takes_cards;
use crate::fees::product_of;
use crate::places::kept;
use crate::plan::setting;

impl Query for GetBookingRules {
    type Answer = BookingRules;
    const FACTS: Facts = Facts {
        name: "get_booking_rules",
        path: "/api/v1/studios/booking-rules",
        title: "The rules for bookings",
        description: "When booking opens and closes, until when one can cancel for free, and how the waitlist works.",
        from: CalledFrom::StudioSites,
        scope: Some(ApiScope::ReadPublic),
    };

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Public
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<BookingRules, Stop> {
        setting(&self.studio_id, repos, ask)?;
        let rules = repos.places().rules(&self.studio_id)?;
        let rules = rules.ok_or(ProblemCode::NotFound)?;
        let currency = merchant_of(&rules.merchant, repos)?.currency.to_string();
        Ok(BookingRules {
            currency,
            rules: rules.booking.into(),
            version: rules.version,
        })
    }
}

impl Command for SetBookingRules {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "set_booking_rules",
        path: "/api/v1/studios/booking-rules/set",
        title: "Change the rules for bookings",
        description: "Replaces the rules of a studio. They count at once, also for what is booked already.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::EditOffer),
    };
    const RISK: Risk = Risk::ReachesPeople;

    fn example() -> Self {
        Self {
            studio_id: Id::example(1),
            rules: BookingPolicy::default().into(),
            version: 1,
        }
    }

    fn needs(&self) -> Need {
        Need::Can(Permission::OfferEdit, Scope::Studio(self.studio_id.clone()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        setting(&self.studio_id, repos, ask)?;
        let before = repos.places().rules(&self.studio_id)?;
        let before = before.ok_or(ProblemCode::NotFound)?;
        let rules = self.rules.over(&before.booking);
        let wrong = rules.wrong_field();
        if let Some(field) = wrong {
            let field = format!("rules.{field}");
            return Err(Refusal::fields(&[(&field, FieldCode::WrongForm)]).into());
        }
        let is_new = before.booking.without_pass != rules.without_pass;
        if is_new && rules.without_pass == WithoutPass::PayOnline {
            check_takes_cards(&before.merchant, repos)?;
        }
        make_products(&rules, &before.merchant, repos, ask)?;
        let places = repos.places();
        kept(places.set_booking_policy(&self.studio_id, &rules, self.version)?)?;
        // A line that could not move may do so now.
        repos.jobs().wake(JobName::MoveWaitlists, ask.now)?;
        let studio = self.studio_id.clone();
        let event = DomainEvent::StudioChanged { studio };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}

/// What a fee is on a bill. It is there before anyone pays it, so that its tax can be set.
fn make_products(
    rules: &BookingPolicy,
    merchant: &Id<Merchant>,
    repos: &dyn Repos,
    ask: &Ask<'_>,
) -> Result<(), Stop> {
    for reason in [FeeReason::LateCancel, FeeReason::NoShow] {
        if rules.fee(reason).is_some() {
            product_of(merchant, reason, repos, ask)?;
        }
    }
    Ok(())
}

/// Without a card nobody could pay, and a place would be kept in vain.
fn check_takes_cards(merchant: &Id<Merchant>, repos: &dyn Repos) -> Result<(), Stop> {
    if takes_cards(merchant, repos)? {
        Ok(())
    } else {
        Err(ProblemCode::NoCards.into())
    }
}

impl Command for GoLive {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "go_live",
        path: "/api/v1/company/go-live",
        title: "Start to take bookings",
        description: "From now on clients can book, and what they use of their passes is written in the books. It cannot be undone.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self { merchant_id: None }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(Need::Can(Permission::CompanyEdit, Scope::Company)))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = merchant(repos, self.merchant_id.as_ref())?;
        if row.state != MerchantState::Setup {
            return Err(ProblemCode::NotOpen.into());
        }
        // The import changes over by itself, with books that begin with what clients have.
        let mut imports = repos.imports().all()?.into_iter();
        let is_open =
            |import: &ImportRow| matches!(import.state, ImportState::Open | ImportState::Applied);
        if imports.any(|import| import.merchant == row.id && is_open(&import)) {
            return Err(ProblemCode::InUse.into());
        }
        repos.books().go_live(&row.id, ask.now)?;
        repos.jobs().wake(JobName::MoveWaitlists, ask.now)?;
        let event = DomainEvent::WentLive { merchant: row.id };
        repos.events().add(&event, ask.actor, ask.now)?;
        Ok(Done {})
    }
}
