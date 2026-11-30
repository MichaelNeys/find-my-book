//! The building a snapshot describes.

use serde::{Deserialize, Serialize};

use crate::key::Key;

/// The building a snapshot describes: the unit of publishing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Building {
    /// Identifies the building.
    pub key: Key<Building>,
    /// Name the visitor sees.
    pub name: String,
    /// IANA timezone, such as `Europe/Brussels`; times are shown in it.
    pub timezone: String,
    /// Version of the published plan; a client refetches when it changes.
    pub plan_version: u32,
}
