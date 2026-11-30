//! Temporary closures of edges or areas.

use serde::{Deserialize, Serialize};

use crate::edge::Edge;
use crate::key::Key;
use crate::level::Level;
use crate::point::Point;
use crate::timestamp::Timestamp;

/// Edges or an area that cannot be used for a while (works, an exhibition).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Closure {
    /// Identifies the closure.
    pub key: Key<Closure>,
    /// The level the closure is on.
    pub level: Key<Level>,
    /// The edges it blocks.
    #[serde(default)]
    pub edges: Vec<Key<Edge>>,
    /// The area of an exhibition, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polygon: Option<Vec<Point>>,
    /// Why, for the visitor ("works").
    pub reason: String,
    /// Start of the closure.
    pub valid_from: Timestamp,
    /// End of the closure.
    pub valid_to: Timestamp,
}
