//! Who works here, and in which roles.

use jiff::Timestamp;
use openmind_core::access::{Permission, RoleAt};
use openmind_core::id::{CustomRole, Id, Person, RoleGrant};

use super::Saved;
use super::people::PersonName;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomRoleRow {
    pub id: Id<CustomRole>,
    pub name: String,
    pub permissions: Vec<Permission>,
    pub version: u32,
}

/// A role that someone holds now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    pub id: Id<RoleGrant>,
    pub person: Id<Person>,
    pub name: PersonName,
    pub held: RoleAt,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewGrant {
    pub id: Id<RoleGrant>,
    pub person: Id<Person>,
    pub role: RoleAt,
    /// `None` for the first owner.
    pub by: Option<Id<Person>>,
}

pub trait TeamRepo {
    /// By name, without the archived ones.
    fn custom_roles(&self) -> Result<Vec<CustomRoleRow>, DbFault>;
    fn add_custom_role(&self, role: &CustomRoleRow, at: Timestamp) -> Result<(), DbFault>;
    /// Writes only if the version is still `role.version`, and adds one to it.
    fn change_custom_role(&self, role: &CustomRoleRow) -> Result<Saved, DbFault>;
    fn archive_custom_role(&self, role: &Id<CustomRole>, at: Timestamp) -> Result<(), DbFault>;

    /// Every role that is held, by the name of the person.
    fn grants(&self) -> Result<Vec<Grant>, DbFault>;
    fn give(&self, grant: &NewGrant, at: Timestamp) -> Result<(), DbFault>;
    fn take(&self, grant: &Id<RoleGrant>, at: Timestamp) -> Result<(), DbFault>;
}
