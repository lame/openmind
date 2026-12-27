//! What the company offers.

use jiff::Timestamp;
use openmind_core::id::{Id, Service};
use openmind_core::slug::Slug;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::Saved;
use openmind_ports::repos::services::{Kinds, ServiceRepo, ServiceRow};

use super::SqlRepos;
use crate::columns::{as_json, at, chosen, json, number, parsed, saved, word};

impl<S: Sql> ServiceRepo for SqlRepos<'_, S> {
    fn all(&self) -> Result<Vec<ServiceRow>, DbFault> {
        self.0.rows(
            "SELECT service_id, kind, slug, copy_json, minutes, default_capacity, delivery, version
             FROM services WHERE archived_at IS NULL ORDER BY service_id",
            &[],
            |row| {
                Ok(ServiceRow {
                    id: parsed(row, "service_id")?,
                    kind: chosen(row, "kind")?,
                    slug: parsed(row, "slug")?,
                    copy: json(row, "copy_json")?,
                    minutes: number(row, "minutes")?,
                    default_capacity: number(row, "default_capacity")?,
                    delivery: chosen(row, "delivery")?,
                    version: number(row, "version")?,
                })
            },
        )
    }

    fn kinds(&self) -> Result<Kinds, DbFault> {
        self.0
            .rows("SELECT service_id, kind FROM services", &[], |row| {
                Ok((parsed(row, "service_id")?, chosen(row, "kind")?))
            })
    }

    fn slugs(&self) -> Result<Vec<Slug>, DbFault> {
        self.0
            .rows("SELECT slug FROM services", &[], |row| parsed(row, "slug"))
    }

    fn add(&self, service: &ServiceRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO services
               (service_id, kind, slug, copy_json, minutes, default_capacity, delivery, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                service.id.as_str().into(),
                word(&service.kind)?,
                service.slug.as_str().into(),
                as_json(&service.copy)?,
                i64::from(service.minutes).into(),
                i64::from(service.default_capacity).into(),
                word(&service.delivery)?,
                i64::from(service.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change(&self, service: &ServiceRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE services
             SET copy_json = ?, minutes = ?, default_capacity = ?, delivery = ?,
               version = version + 1
             WHERE service_id = ? AND version = ?",
            &[
                as_json(&service.copy)?,
                i64::from(service.minutes).into(),
                i64::from(service.default_capacity).into(),
                word(&service.delivery)?,
                service.id.as_str().into(),
                i64::from(service.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn archive(&self, service: &Id<Service>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE services SET archived_at = ? WHERE service_id = ?",
            &[at(now), service.as_str().into()],
        )?;
        Ok(())
    }
}
