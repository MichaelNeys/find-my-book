//! What visitors search for.

use serde::{Deserialize, Serialize};

use crate::key::Key;

/// Something that is searched for: a book, a product, an artwork.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    /// Identifies the item.
    pub key: Key<Item>,
    /// Defined by the tenant: "book", "product", ...
    #[serde(rename = "type")]
    pub item_type: String,
    /// Title the visitor sees and searches for.
    pub title: String,
    /// An outside identifier, such as an ISBN.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub external_id: Option<String>,
    /// Fields that depend on the tenant, such as the author.
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub meta: serde_json::Map<String, serde_json::Value>,
}
