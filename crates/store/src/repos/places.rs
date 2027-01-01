//! Studios, their addresses, and the rooms there.

use jiff::Timestamp;
use openmind_core::booking::policy::BookingPolicy;
use openmind_core::desk::DeskPolicy;
use openmind_core::id::{Id, Location, Room, Studio};
use openmind_core::studio::StudioState;
use openmind_core::substitute::SubstitutePolicy;
use openmind_ports::database::{DbFault, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::places::{LocationRow, PlaceRepo, RoomRow, StudioRow, StudioRules};
use serde::Deserialize;

use super::SqlRepos;
use crate::columns::{as_json, at, chosen, first, json, number, parsed, saved, word};

/// `policy_json`. What is not in it has its usual value.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Policy {
    booking: BookingPolicy,
    substitutes: SubstitutePolicy,
    desk: DeskPolicy,
}

impl<S: Sql> SqlRepos<'_, S> {
    /// Replaces one part of the policy, and leaves the others.
    fn set_policy(
        &self,
        (part, policy): (&'static str, SqlValue),
        studio: &Id<Studio>,
        version: u32,
    ) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE studios SET policy_json = json_set(policy_json, ?, json(?)),
               version = version + 1
             WHERE studio_id = ? AND version = ?",
            &[
                part.into(),
                policy,
                studio.as_str().into(),
                i64::from(version).into(),
            ],
        )?;
        Ok(saved(changed))
    }
}

impl<S: Sql> PlaceRepo for SqlRepos<'_, S> {
    fn studios(&self) -> Result<Vec<StudioRow>, DbFault> {
        self.0.rows(
            "SELECT studio_id, slug, name, style, time_zone, locale, state, version FROM studios
             ORDER BY created_at, studio_id",
            &[],
            |row| {
                Ok(StudioRow {
                    id: parsed(row, "studio_id")?,
                    slug: parsed(row, "slug")?,
                    name: row.text("name")?,
                    style: chosen(row, "style")?,
                    time_zone: parsed(row, "time_zone")?,
                    locale: parsed(row, "locale")?,
                    state: chosen(row, "state")?,
                    version: number(row, "version")?,
                })
            },
        )
    }

    fn add_studio(&self, studio: &StudioRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO studios
               (studio_id, slug, name, style, time_zone, locale, state, version, created_at,
                policy_json, merchant_id)
             SELECT ?, ?, ?, ?, ?, ?, ?, ?, ?, '{}', merchant_id FROM merchants
             ORDER BY created_at, merchant_id LIMIT 1",
            &[
                studio.id.as_str().into(),
                studio.slug.as_str().into(),
                studio.name.as_str().into(),
                word(&studio.style)?,
                studio.time_zone.name().into(),
                studio.locale.as_str().into(),
                word(&studio.state)?,
                i64::from(studio.version).into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn change_studio(&self, studio: &StudioRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE studios
             SET name = ?, style = ?, time_zone = ?, locale = ?, version = version + 1
             WHERE studio_id = ? AND version = ?",
            &[
                studio.name.as_str().into(),
                word(&studio.style)?,
                studio.time_zone.name().into(),
                studio.locale.as_str().into(),
                studio.id.as_str().into(),
                i64::from(studio.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn rules(&self, studio: &Id<Studio>) -> Result<Option<StudioRules>, DbFault> {
        let found = self.0.rows(
            "SELECT merchant_id, policy_json, version FROM studios WHERE studio_id = ?",
            &[studio.as_str().into()],
            |row| {
                let policy: Policy = json(row, "policy_json")?;
                Ok(StudioRules {
                    merchant: parsed(row, "merchant_id")?,
                    booking: policy.booking,
                    substitutes: policy.substitutes,
                    desk: policy.desk,
                    version: number(row, "version")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn set_booking_policy(
        &self,
        studio: &Id<Studio>,
        policy: &BookingPolicy,
        version: u32,
    ) -> Result<Saved, DbFault> {
        self.set_policy(("$.booking", as_json(policy)?), studio, version)
    }

    fn set_substitute_policy(
        &self,
        studio: &Id<Studio>,
        policy: SubstitutePolicy,
        version: u32,
    ) -> Result<Saved, DbFault> {
        self.set_policy(("$.substitutes", as_json(&policy)?), studio, version)
    }

    fn set_desk_policy(
        &self,
        studio: &Id<Studio>,
        policy: DeskPolicy,
        version: u32,
    ) -> Result<Saved, DbFault> {
        self.set_policy(("$.desk", as_json(&policy)?), studio, version)
    }

    fn set_state(&self, studio: &Id<Studio>, state: StudioState) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE studios SET state = ? WHERE studio_id = ?",
            &[word(&state)?, studio.as_str().into()],
        )?;
        Ok(())
    }

    fn locations(&self) -> Result<Vec<LocationRow>, DbFault> {
        self.0.rows(
            "SELECT location_id, studio_id, name, address_json, version FROM locations
             WHERE archived_at IS NULL ORDER BY location_id",
            &[],
            |row| {
                Ok(LocationRow {
                    id: parsed(row, "location_id")?,
                    studio: parsed(row, "studio_id")?,
                    name: row.text("name")?,
                    address: json(row, "address_json")?,
                    version: number(row, "version")?,
                })
            },
        )
    }

    fn add_location(&self, location: &LocationRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO locations (location_id, studio_id, name, address_json, version)
             VALUES (?, ?, ?, ?, ?)",
            &[
                location.id.as_str().into(),
                location.studio.as_str().into(),
                location.name.as_str().into(),
                as_json(&location.address)?,
                i64::from(location.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change_location(&self, location: &LocationRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE locations SET name = ?, address_json = ?, version = version + 1
             WHERE location_id = ? AND version = ?",
            &[
                location.name.as_str().into(),
                as_json(&location.address)?,
                location.id.as_str().into(),
                i64::from(location.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn archive_location(&self, location: &Id<Location>, now: Timestamp) -> Result<(), DbFault> {
        for archive in [
            "UPDATE rooms SET archived_at = ? WHERE location_id = ? AND archived_at IS NULL",
            "UPDATE locations SET archived_at = ? WHERE location_id = ?",
        ] {
            self.0.run(archive, &[at(now), location.as_str().into()])?;
        }
        Ok(())
    }

    fn rooms(&self) -> Result<Vec<RoomRow>, DbFault> {
        self.0.rows(
            "SELECT room_id, location_id, name, capacity, version FROM rooms
             WHERE archived_at IS NULL ORDER BY room_id",
            &[],
            |row| {
                Ok(RoomRow {
                    id: parsed(row, "room_id")?,
                    location: parsed(row, "location_id")?,
                    name: row.text("name")?,
                    capacity: number(row, "capacity")?,
                    version: number(row, "version")?,
                })
            },
        )
    }

    fn add_room(&self, room: &RoomRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO rooms (room_id, location_id, name, capacity, version)
             VALUES (?, ?, ?, ?, ?)",
            &[
                room.id.as_str().into(),
                room.location.as_str().into(),
                room.name.as_str().into(),
                i64::from(room.capacity).into(),
                i64::from(room.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change_room(&self, room: &RoomRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE rooms SET name = ?, capacity = ?, version = version + 1
             WHERE room_id = ? AND version = ?",
            &[
                room.name.as_str().into(),
                i64::from(room.capacity).into(),
                room.id.as_str().into(),
                i64::from(room.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn archive_room(&self, room: &Id<Room>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE rooms SET archived_at = ? WHERE room_id = ?",
            &[at(now), room.as_str().into()],
        )?;
        Ok(())
    }
}
