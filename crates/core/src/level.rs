//! A floor of the building.

use serde::{Deserialize, Serialize};

use crate::key::Key;
use crate::ordinal::Ordinal;
use crate::point::Vertex;

/// A floor or mezzanine: one plane with its own outline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    /// Identifies the level.
    pub key: Key<Level>,
    /// Sort and uniqueness key within the building (3.5 for a mezzanine).
    pub ordinal: Ordinal,
    /// Name the visitor sees, such as "Mezzanine 3½".
    pub name: String,
    /// Height above the ground floor, in metres.
    pub elevation_m: f64,
    /// Corners of the floor's outline, in order.
    pub outline: Vec<Vertex>,
}
