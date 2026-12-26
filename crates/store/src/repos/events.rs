//! What happened, in order.

use jiff::Timestamp;
use openmind_core::access::Actor;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::{DomainEvent, EventRepo};

use super::SqlRepos;

impl<S: Sql> EventRepo for SqlRepos<'_, S> {
    fn add(&self, event: &DomainEvent, by: &Actor, at: Timestamp) -> Result<(), DbFault> {
        let mut json = serde_json::to_value(event).map_err(|_| DbFault::TooLarge)?;
        let fields = json.as_object_mut().ok_or(DbFault::TooLarge)?;
        let kind = fields.remove("kind").ok_or(DbFault::TooLarge)?;
        fields.insert("v".to_owned(), 1.into());
        let (subject_kind, subject) = event.subject();
        let (actor_kind, actor_id) = match by {
            Actor::Visitor => ("visitor", None),
            Actor::Person { id, .. } => ("person", Some(id.as_str())),
            Actor::Agent { grant, .. } => ("agent", Some(grant.as_str())),
            Actor::Job(name) => ("job", Some(name.as_str())),
        };
        self.0.run(
            "INSERT INTO events (kind, subject_kind, subject_id, actor_kind, actor_id, event_json, at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                kind.as_str().into(),
                subject_kind.into(),
                subject.into(),
                actor_kind.into(),
                actor_id.into(),
                json.to_string().as_str().into(),
                at.as_millisecond().into(),
            ],
        )?;
        Ok(())
    }
}
