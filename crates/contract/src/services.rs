//! What the company offers: kinds of classes, courses and private sessions.

use std::collections::BTreeMap;

use openmind_core::id::{Id, Service};
use openmind_core::service::{Delivery, ServiceKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Services {
    pub items: Vec<ServiceInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ServiceInfo {
    pub service_id: Id<Service>,
    pub kind: ServiceKind,
    /// Its part of a web address.
    pub slug: String,
    /// By language. The company's own language is always there.
    pub copy: BTreeMap<String, ServiceCopy>,
    pub minutes: u32,
    pub default_capacity: u32,
    pub delivery: Delivery,
    /// To send with the next change.
    pub version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ServiceCopy {
    #[schemars(length(min = 1, max = 80))]
    pub name: String,
    /// One or two sentences for a list.
    #[serde(default)]
    #[schemars(length(max = 300))]
    pub summary: String,
    #[serde(default)]
    #[schemars(length(max = 5000))]
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateService {
    pub kind: ServiceKind,
    /// By language. It must have the company's own.
    pub copy: BTreeMap<String, ServiceCopy>,
    /// How long it takes.
    #[schemars(range(min = 5, max = 1440))]
    pub minutes: u32,
    /// How many people can join, unless a time says otherwise.
    #[schemars(range(min = 1, max = 10_000))]
    pub default_capacity: u32,
    pub delivery: Delivery,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ServiceCreated {
    pub service_id: Id<Service>,
}

/// Replaces what is said about a service. Times that are planned already keep their length and
/// their places.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeService {
    pub service_id: Id<Service>,
    pub copy: BTreeMap<String, ServiceCopy>,
    #[schemars(range(min = 5, max = 1440))]
    pub minutes: u32,
    #[schemars(range(min = 1, max = 10_000))]
    pub default_capacity: u32,
    pub delivery: Delivery,
    pub version: u32,
}

/// It can no longer be planned or found. What was held stays in the history.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArchiveService {
    pub service_id: Id<Service>,
}
