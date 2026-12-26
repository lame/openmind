//! Taking everything along.

use jiff::Timestamp;
use openmind_core::id::{Export, Id, Merchant};
use openmind_core::import::ImportPart;
use openmind_core::import::columns::Field;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Begins to take everything along. The files can be read for a day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StartExport {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExportStarted {
    pub export_id: Id<Export>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListExports {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Exports {
    /// The newest first.
    pub items: Vec<ExportInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExportInfo {
    pub export_id: Id<Export>,
    pub by_name: String,
    #[schemars(with = "String")]
    pub at: Timestamp,
}

/// Some rows about one thing, as another Openmind reads them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadExport {
    pub export_id: Id<Export>,
    /// Needed when the company has several.
    #[serde(default)]
    pub merchant_id: Option<Id<Merchant>>,
    pub part: ImportPart,
    /// What the answer before gave as `next`.
    #[serde(default)]
    pub after: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExportRows {
    pub headers: Vec<Field>,
    pub rows: Vec<Vec<String>>,
    /// Missing after the last ones.
    pub next: Option<String>,
}

/// Some rows of every table there is, one after the other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadAllTables {
    pub export_id: Id<Export>,
    /// With the answers to forms, and with notes that are marked sensitive.
    #[serde(default)]
    pub with_sensitive: bool,
    #[serde(default)]
    pub after: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ExportLines {
    /// Each a JSON object with the name of its `table` and the `row`, by column.
    pub lines: Vec<String>,
    pub next: Option<String>,
}
