//! What the company offers.

use std::collections::BTreeMap;

use jiff::Timestamp;
use openmind_contract::services::ServiceCopy;
use openmind_core::id::{Id, Service};
use openmind_core::service::{Delivery, ServiceKind};
use openmind_core::slug::Slug;

use super::Saved;
use crate::database::DbFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceRow {
    pub id: Id<Service>,
    pub kind: ServiceKind,
    pub slug: Slug,
    /// By language.
    pub copy: BTreeMap<String, ServiceCopy>,
    pub minutes: u32,
    pub default_capacity: u32,
    pub delivery: Delivery,
    pub version: u32,
}

/// The kind of each service.
pub type Kinds = Vec<(Id<Service>, ServiceKind)>;

pub trait ServiceRepo {
    /// In the order they were made, without the archived ones.
    fn all(&self) -> Result<Vec<ServiceRow>, DbFault>;
    /// The kind of each, also of the archived ones: what they sold and planned goes on.
    fn kinds(&self) -> Result<Kinds, DbFault>;
    /// Those of the archived ones too, so an old address never leads to something else.
    fn slugs(&self) -> Result<Vec<Slug>, DbFault>;
    fn add(&self, service: &ServiceRow) -> Result<(), DbFault>;
    /// Everything but the kind and the slug. Writes only if the version is still that of the row,
    /// and adds one to it.
    fn change(&self, service: &ServiceRow) -> Result<Saved, DbFault>;
    fn archive(&self, service: &Id<Service>, at: Timestamp) -> Result<(), DbFault>;
}
