//! Where items are.

use serde::{Deserialize, Serialize};

use crate::item::Item;
use crate::key::Key;
use crate::rack::Rack;
use crate::timestamp::Timestamp;

/// Where an item is, possibly only for a while.
///
/// A placement with a time window overrides the item's permanent placement
/// while it lasts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placement {
    /// The item that is placed.
    pub item: Key<Item>,
    /// The rack it is on.
    pub rack: Key<Rack>,
    /// Number of copies on that rack; at least 1.
    #[serde(default = "default_copies")]
    pub copies: u32,
    /// Start of a temporary placement; `None` for a permanent one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_from: Option<Timestamp>,
    /// End of a temporary placement; `None` for a permanent one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_to: Option<Timestamp>,
}

/// Returns the number of copies of a placement that does not state it.
///
/// # Returns
///
/// `1`.
fn default_copies() -> u32 {
    1
}
