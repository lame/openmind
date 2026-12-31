//! The owner's actions for a move: make a ticket, see where it stands, and end it.

use openmind_contract::me::Done;
use openmind_contract::moving::{EndMove, GetMove, MakeMoveTicket, MoveState, MoveTicketMade};
use openmind_contract::problem::ProblemCode;
use openmind_contract::sign_in::Token;
use openmind_core::access::{Actor, HeldRole, Need, Permission, Role, RoleAt, Scope};
use openmind_core::id::{Id, Person};
use openmind_core::keys::token_hash;
use openmind_core::moving::{MoveTicket, OldSide, TICKET_LASTS};
use openmind_core::sign_in::after;
use openmind_core::variable::Variable;
use openmind_ports::database::DbFault;
use openmind_ports::decide::About;
use openmind_ports::repos::moves::MoveNow;
use openmind_ports::repos::{DomainEvent, Repos};

use super::old::{self, World};
use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, RuledBy, Stop};

fn manages() -> Need {
    Need::Can(Permission::CompanyEdit, Scope::Company)
}

/// The whole company, for one of its owners. An administrator is not enough.
fn about_company() -> About {
    About {
        role: Some(RoleAt {
            role: HeldRole::Named(Role::Owner),
            at: Scope::Company,
        }),
        ..About::at(Scope::Company)
    }
}

fn is_owner(ask: &Ask<'_>) -> bool {
    let Actor::Person { roles, .. } = ask.actor else {
        return false;
    };
    roles
        .iter()
        .any(|held| held.role == HeldRole::Named(Role::Owner) && held.at == Scope::Company)
}

fn only_owner(ask: &Ask<'_>) -> Result<(), Stop> {
    if is_owner(ask) {
        Ok(())
    } else {
        Err(ProblemCode::NotAllowed.into())
    }
}

/// Only a real instance can move: not a try-out and not a deployment for tests.
fn is_live(repos: &dyn Repos, ask: &Ask<'_>) -> Result<(), Stop> {
    if ask.secrets.is_test || repos.try_out().is_one()? {
        return Err(ProblemCode::NotAllowed.into());
    }
    Ok(())
}

fn has_second_factor(repos: &dyn Repos, person: &Id<Person>) -> Result<bool, Stop> {
    let app = repos.factors().authenticator(person)?;
    if app.is_some_and(|app| app.confirmed_at.is_some()) {
        return Ok(true);
    }
    Ok(repos.factors().recovery_codes_left(person)? > 0)
}

fn previous_ticket(repos: &dyn Repos, now: jiff::Timestamp) -> Result<Option<OldSide>, Stop> {
    match repos.moves().current()? {
        None => Ok(None),
        Some(MoveNow::New(_)) => Err(ProblemCode::NotAllowed.into()),
        Some(MoveNow::Old(old)) => old
            .settle(now)
            .map_err(|_| DbFault::Corrupt { column: "state" }.into()),
    }
}

fn world_of(ask: &Ask<'_>) -> World {
    let email_from = ask
        .secrets
        .variables
        .get(Variable::EmailFrom)
        .map(|value| value.reveal().to_owned());
    World {
        release: None,
        email_from,
        given: ask.secrets.given.clone(),
        root_key_name: Some(ask.secrets.root.name()),
    }
}

impl Command for MakeMoveTicket {
    type Done = MoveTicketMade;
    const FACTS: Facts = Facts {
        name: "make_move_ticket",
        path: "/api/v1/moves/ticket",
        title: "Make a ticket to move the studio",
        description: "Makes the ticket that another instance uses to take this company's root key and data. Shown once. Only an owner with a second factor can make it, and a new ticket ends the one before.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const RULED_BY: RuledBy = RuledBy::There;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(manages()))
    }

    fn about(&self, _repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        Ok(about_company())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MoveTicketMade, Stop> {
        only_owner(ask)?;
        is_live(repos, ask)?;
        let person = ask.person()?;
        if !has_second_factor(repos, person)? {
            // A passkey belongs to the old address, so it opens nothing at the new one.
            return Err(ProblemCode::NeedsStrongSignIn.into());
        }
        let previous = previous_ticket(repos, ask.now)?;
        let ticket = MoveTicket::new_random(ask.random(), ask.origin.to_owned());
        let take_hash = token_hash(ticket.take().reveal());
        let sealed_root = ticket.seal_root(&ask.secrets.root, ask.random());
        let mut side = OldSide::make(
            previous.as_ref(),
            take_hash,
            sealed_root,
            person.clone(),
            ask.now,
        )
        .map_err(old::no_stop)?;
        ask.origin.clone_into(&mut side.address);
        repos.moves().set_old(Some(&side), ask.now)?;
        let event = DomainEvent::MoveChanged;
        repos.events().add(&event, ask.actor, ask.now)?;
        old::tell_owners(repos, ask, &openmind_ports::effects::Notice::MoveTicketMade)?;
        Ok(MoveTicketMade {
            ticket: Token(ticket.text()),
            ends_at: after(ask.now, TICKET_LASTS),
        })
    }
}

impl Query for GetMove {
    type Answer = MoveState;
    const FACTS: Facts = Facts {
        name: "get_move",
        path: "/api/v1/moves",
        title: "Where the move stands",
        description: "The ticket, who made it and when, who took it and when, when it ends, and the people who can sign in only with a passkey.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn about(&self, _repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        Ok(about_company())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<MoveState, Stop> {
        only_owner(ask)?;
        is_live(repos, ask)?;
        let old = old::settled_view(repos, ask.now)?.ok_or(ProblemCode::NotFound)?;
        Ok(old::state_of(repos, &old, &world_of(ask))?)
    }
}

impl Command for EndMove {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "end_move",
        path: "/api/v1/moves/end",
        title: "End the ticket to move the studio",
        description: "Takes back the ticket of a move, until the old instance stops. The claim that was taken with it stops working too.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const RULED_BY: RuledBy = RuledBy::There;

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        manages()
    }

    fn about(&self, _repos: &dyn Repos, _ask: &Ask<'_>) -> Result<About, Stop> {
        Ok(about_company())
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        only_owner(ask)?;
        is_live(repos, ask)?;
        old::end_in(repos, ask)?;
        Ok(Done {})
    }
}
