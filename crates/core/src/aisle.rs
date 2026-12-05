//! Aisles between racks.

use serde::{Deserialize, Serialize};

use crate::key::Key;
use crate::level::Level;

/// A walkway with racks on one or both sides.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Aisle {
    /// Identifies the aisle.
    pub key: Key<Aisle>,
    /// The level the aisle is on.
    pub level: Key<Level>,
    /// The letter in every rack code along the aisle ("K"); unique per level.
    pub code: String,
    /// Width in metres.
    pub width_m: f64,
}
