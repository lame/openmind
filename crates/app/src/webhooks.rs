//! Servers of the studio's own that are told what happens. A purchase never waits for them.

pub mod sending;

use jiff::{SignedDuration, Timestamp};
use openmind_contract::me::Done;
use openmind_contract::problem::{FieldCode, ProblemCode};
use openmind_contract::sign_in::Token;
use openmind_contract::webhooks::{
    AddWebhook, ListEvents, PublicEventKind, PublicEvents, RemoveWebhook, ReplaceWebhookSecret,
    ResumeWebhook, WebhookInfo, WebhookSecret, Webhooks,
};
use openmind_core::access::{Actor, ApiScope, Need, Permission, Scope};
use openmind_core::id::{Id, WebhookTarget};
use openmind_core::keys::{Purpose, RootKey};
use openmind_core::secret::Secret;
use openmind_core::sign_in::after;
use openmind_core::site::CalledAddress;
use openmind_ports::repos::webhooks::WebhookRow;
use openmind_ports::repos::{DomainEvent, Repos};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::action::{Ask, CalledFrom, Command, Facts, Query, Risk, Stop};
use crate::form::Form;

const MOST: usize = 10;
const AT_ONCE: u32 = 100;
const BOTH_SECRETS: SignedDuration = SignedDuration::from_hours(7 * 24);

/// What a server hears says who came and who paid, so it is for the same people as its address.
fn edits() -> Need {
    Need::Can(Permission::CompanyEdit, Scope::Company)
}

fn find(id: &Id<WebhookTarget>, repos: &dyn Repos) -> Result<WebhookRow, Stop> {
    let mut all = repos.webhooks().all()?.into_iter();
    let found = all.find(|row| row.id == *id);
    Ok(found.ok_or(ProblemCode::NotFound)?)
}

fn changed(repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
    let event = DomainEvent::WebhooksChanged;
    repos.events().add(&event, ask.actor, ask.now)?;
    Ok(Done {})
}

/// Nothing of it is kept, because we can always make it again.
fn secret(root: &RootKey, id: &Id<WebhookTarget>, number: u32) -> Secret {
    let mark = root.mark_text(Purpose::Webhook, &format!("{id}.{number}"));
    Secret::new(format!("ows_{mark}"))
}

/// Of all of its secrets that are good now, so that a server can be given a new one in peace.
fn signature(root: &RootKey, row: &WebhookRow, body: &str, now: Timestamp) -> String {
    let at = now.as_second().to_string();
    let old = row.old_secret_until.filter(|until| *until > now);
    let old = old.and_then(|_| row.secret_number.checked_sub(1));
    let mut text = format!("t={at}");
    for number in [Some(row.secret_number), old].into_iter().flatten() {
        let secret = secret(root, &row.id, number);
        let parts = [at.as_bytes(), b".", body.as_bytes()];
        if let Some(mark) = openmind_core::signed::sign_hex(&secret, &parts) {
            text = format!("{text},v1={mark}");
        }
    }
    text
}

/// The path of an address is often its secret, so an agent sees only the host.
fn address_for(ask: &Ask<'_>, address: String) -> String {
    if matches!(ask.actor, Actor::Person { .. }) {
        return address;
    }
    let read = address.parse::<CalledAddress>();
    read.map(|address| address.host().to_owned())
        .unwrap_or_default()
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListWebhooks {}

impl Query for ListWebhooks {
    type Answer = Webhooks;
    const FACTS: Facts = Facts {
        name: "list_webhooks",
        path: "/api/v1/webhooks",
        title: "Servers that are told",
        description: "The servers of the studio's own that are told when something happens, and whether they answer. An agent sees only the host of each address, because the rest can be a secret.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadStudio),
    };

    fn example() -> Self {
        Self {}
    }

    fn needs(&self) -> Need {
        edits()
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Webhooks, Stop> {
        let all = repos.webhooks().all()?.into_iter();
        let items = all.map(|row| WebhookInfo {
            webhook_target_id: row.id,
            address: address_for(ask, row.url),
            kinds: row.kinds,
            last_heard_at: row.last_ok_at,
            both_sign_until: row.old_secret_until.filter(|until| *until > ask.now),
            failing_since: row.failing_since,
            paused: row.paused_at.is_some(),
        });
        Ok(Webhooks {
            items: items.collect(),
        })
    }
}

impl Query for ListEvents {
    type Answer = PublicEvents;
    const FACTS: Facts = Facts {
        name: "list_events",
        path: "/api/v1/events",
        title: "What happened",
        description: "What happened after a number, the oldest first: bookings, classes, orders, the offer and erased clients, by their ids. For a server that missed something it should have been told, or that asks instead of being told.",
        from: CalledFrom::OwnPages,
        scope: Some(ApiScope::ReadPeople),
    };

    fn example() -> Self {
        Self { after: 0 }
    }

    fn needs(&self) -> Need {
        edits()
    }

    fn run(&self, repos: &dyn Repos, _ask: &Ask<'_>) -> Result<PublicEvents, Stop> {
        let all = &PublicEventKind::ALL;
        let items = repos.webhooks().events_after(self.after, all, AT_ONCE)?;
        Ok(PublicEvents { items })
    }
}

impl Command for AddWebhook {
    type Done = WebhookSecret;
    const FACTS: Facts = Facts {
        name: "add_webhook",
        path: "/api/v1/webhooks/add",
        title: "Tell a server what happens",
        description: "From now on this address gets a signed message each time something of these kinds happens. It has only ids, and the server reads the rest with a key of its own. The answer has the secret that the messages are signed with, which is shown once. Ten addresses at most.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            address: "https://www.example.com/hooks/openmind".to_owned(),
            kinds: vec![PublicEventKind::OrderPaid, PublicEventKind::BookingChanged],
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(edits()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<WebhookSecret, Stop> {
        let mut form = Form::default();
        let address = form.read::<CalledAddress>("address", &self.address);
        if self.kinds.is_empty() {
            form.refuse("kinds", FieldCode::Missing);
        }
        form.finish()?;
        let by = ask.person()?;
        if repos.webhooks().all()?.len() >= MOST {
            return Err(ProblemCode::WrongMoment.into());
        }
        let mut kinds = self.kinds.clone();
        kinds.sort_unstable();
        kinds.dedup();
        let row = WebhookRow {
            id: ask.new_id()?,
            url: address?.as_str().to_owned(),
            kinds,
            secret_number: 1,
            old_secret_until: None,
            // It hears of nothing that was before.
            sent_seq: repos.events().newest()?,
            last_ok_at: None,
            failing_since: None,
            paused_at: None,
        };
        repos.webhooks().add(&row, by)?;
        changed(repos, ask)?;
        Ok(told_once(&row, ask))
    }
}

fn told_once(row: &WebhookRow, ask: &Ask<'_>) -> WebhookSecret {
    WebhookSecret {
        webhook_target_id: row.id.clone(),
        secret: Token(secret(&ask.secrets.root, &row.id, row.secret_number)),
    }
}

impl Command for ReplaceWebhookSecret {
    type Done = WebhookSecret;
    const FACTS: Facts = Facts {
        name: "replace_webhook_secret",
        path: "/api/v1/webhooks/secret/replace",
        title: "Make a new secret for a server",
        description: "Messages to this server are signed with the new secret at once, and for 7 days with the one before as well. Until then there is no third one. Where someone got hold of a secret, or the new one was lost, remove the address and add it again.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;
    const SHOWN_ONCE: bool = true;

    fn example() -> Self {
        Self {
            webhook_target_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(edits()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<WebhookSecret, Stop> {
        let mut row = find(&self.webhook_target_id, repos)?;
        if row.old_secret_until.is_some_and(|until| until > ask.now) {
            // The one that the server has may be the older of the two.
            return Err(ProblemCode::WrongMoment.into());
        }
        row.secret_number = row.secret_number.saturating_add(1);
        row.old_secret_until = Some(after(ask.now, BOTH_SECRETS));
        repos.webhooks().keep(&row)?;
        changed(repos, ask)?;
        Ok(told_once(&row, ask))
    }
}

impl Command for ResumeWebhook {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "resume_webhook",
        path: "/api/v1/webhooks/resume",
        title: "Tell a server again",
        description: "For a server that did not answer for a day and was told nothing since. It hears of all it missed, in order.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            webhook_target_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(edits()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = find(&self.webhook_target_id, repos)?;
        if row.paused_at.is_none() {
            return Err(ProblemCode::WrongMoment.into());
        }
        repos.webhooks().keep(&WebhookRow {
            failing_since: None,
            paused_at: None,
            ..row
        })?;
        changed(repos, ask)
    }
}

impl Command for RemoveWebhook {
    type Done = Done;
    const FACTS: Facts = Facts {
        name: "remove_webhook",
        path: "/api/v1/webhooks/remove",
        title: "No longer tell a server",
        description: "This address is told nothing more, and its secret is worth nothing from now on.",
        from: CalledFrom::OwnPages,
        scope: None,
    };
    const RISK: Risk = Risk::Access;

    fn example() -> Self {
        Self {
            webhook_target_id: Id::example(1),
        }
    }

    fn needs(&self) -> Need {
        Need::Strong(Box::new(edits()))
    }

    fn run(&self, repos: &dyn Repos, ask: &Ask<'_>) -> Result<Done, Stop> {
        let row = find(&self.webhook_target_id, repos)?;
        repos.webhooks().remove(&row.id)?;
        changed(repos, ask)
    }
}
