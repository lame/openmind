//! Who works here, and in which roles.

use jiff::Timestamp;
use openmind_core::access::{HeldRole, Permission, RoleAt, Scope};
use openmind_core::id::{CustomRole, Id, RoleGrant};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::team::{CustomRoleRow, Grant, NewGrant, TeamRepo};

use super::SqlRepos;
use crate::columns::{at, chosen, json, maybe_parsed, number, parsed, word};

/// Reads `role`, `custom_role_id`, `studio_id`, `role_name` and `permissions_json`.
pub fn role_at(row: &dyn Row) -> Result<RoleAt, DbFault> {
    let role = match maybe_parsed(row, "custom_role_id")? {
        None => HeldRole::Named(chosen(row, "role")?),
        Some(id) => HeldRole::Custom {
            id,
            name: row.text("role_name")?,
            permissions: json(row, "permissions_json")?,
        },
    };
    let studio = maybe_parsed(row, "studio_id")?;
    Ok(RoleAt {
        role,
        at: studio.map_or(Scope::Company, Scope::Studio),
    })
}

fn listed(permissions: &[Permission]) -> Result<SqlValue, DbFault> {
    let text = serde_json::to_string(permissions).map_err(|_| DbFault::TooLarge)?;
    Ok(text.as_str().into())
}

impl<S: Sql> TeamRepo for SqlRepos<'_, S> {
    fn custom_roles(&self) -> Result<Vec<CustomRoleRow>, DbFault> {
        self.0.rows(
            "SELECT custom_role_id, name, permissions_json, version FROM custom_roles
             WHERE archived_at IS NULL ORDER BY name COLLATE NOCASE",
            &[],
            |row| {
                Ok(CustomRoleRow {
                    id: parsed(row, "custom_role_id")?,
                    name: row.text("name")?,
                    permissions: json(row, "permissions_json")?,
                    version: number(row, "version")?,
                })
            },
        )
    }

    fn add_custom_role(&self, role: &CustomRoleRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO custom_roles (custom_role_id, name, permissions_json, version, created_at)
             VALUES (?, ?, ?, ?, ?)",
            &[
                role.id.as_str().into(),
                role.name.as_str().into(),
                listed(&role.permissions)?,
                i64::from(role.version).into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn change_custom_role(&self, role: &CustomRoleRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE custom_roles SET name = ?, permissions_json = ?, version = version + 1
             WHERE custom_role_id = ? AND version = ?",
            &[
                role.name.as_str().into(),
                listed(&role.permissions)?,
                role.id.as_str().into(),
                i64::from(role.version).into(),
            ],
        )?;
        Ok(match changed {
            0 => Saved::SomeoneElseChangedIt,
            _ => Saved::Yes,
        })
    }

    fn archive_custom_role(&self, role: &Id<CustomRole>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE custom_roles SET archived_at = ? WHERE custom_role_id = ?",
            &[at(now), role.as_str().into()],
        )?;
        Ok(())
    }

    fn grants(&self) -> Result<Vec<Grant>, DbFault> {
        self.0.rows(
            "SELECT role_grant_id, person_id, given_name, family_name, role, custom_role_id,
               studio_id, name AS role_name, permissions_json
             FROM role_grants JOIN people USING (person_id)
               LEFT JOIN custom_roles USING (custom_role_id)
             WHERE revoked_at IS NULL AND state = 'active'
             ORDER BY family_name COLLATE NOCASE, given_name COLLATE NOCASE, person_id,
               role_grant_id",
            &[],
            |row| {
                Ok(Grant {
                    id: parsed(row, "role_grant_id")?,
                    person: parsed(row, "person_id")?,
                    name: PersonName {
                        given: row.text("given_name")?,
                        family: row.text("family_name")?,
                    },
                    held: role_at(row)?,
                })
            },
        )
    }

    fn give(&self, grant: &NewGrant, now: Timestamp) -> Result<(), DbFault> {
        let (role, custom) = match &grant.role.role {
            HeldRole::Named(role) => (word(role)?, None),
            HeldRole::Custom { id, .. } => ("custom".into(), Some(id.as_str())),
        };
        let studio = match &grant.role.at {
            Scope::Company => None,
            Scope::Studio(studio) => Some(studio.as_str()),
        };
        self.0.run(
            "INSERT INTO role_grants (role_grant_id, person_id, role, custom_role_id, studio_id,
               granted_by, granted_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                grant.id.as_str().into(),
                grant.person.as_str().into(),
                role,
                custom.into(),
                studio.into(),
                grant.by.as_ref().map(Id::as_str).into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn take(&self, grant: &Id<RoleGrant>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE role_grants SET revoked_at = ? WHERE role_grant_id = ?",
            &[at(now), grant.as_str().into()],
        )?;
        Ok(())
    }
}
