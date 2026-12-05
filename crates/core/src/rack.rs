//! Racks, tables and displays that hold items.

use serde::{Deserialize, Serialize};

use crate::aisle::Aisle;
use crate::key::Key;
use crate::level::Level;
use crate::timestamp::Timestamp;

/// What kind of furniture holds the items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RackKind {
    /// An ordinary rack in an aisle, with one access point.
    Rack,
    /// A rack at the head of a block of racks, facing the main aisle.
    HeadRack,
    /// A table, reachable from every free side.
    Table,
    /// A display or display case, reachable from every free side.
    DisplayCase,
}

/// Anything items are stored on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rack {
    /// Identifies the rack.
    pub key: Key<Rack>,
    /// The level the rack stands on.
    pub level: Key<Level>,
    /// The aisle the rack is reached from; `None` for free-standing tables
    /// and displays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aisle: Option<Key<Aisle>>,
    /// The code the visitor sees and types ("K01"); unique per level.
    pub code: String,
    /// What kind of furniture it is.
    pub kind: RackKind,
    /// Links the two back-to-back halves of one physical unit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<u32>,
    /// Centre, east of the origin, in metres.
    pub x: f64,
    /// Centre, north of the origin, in metres.
    pub y: f64,
    /// Width in metres.
    pub width_m: f64,
    /// Depth in metres.
    pub depth_m: f64,
    /// Rotation in degrees, from 0 up to 360.
    #[serde(default)]
    pub rotation_deg: f64,
    /// Start of a temporary display; `None` for a permanent rack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_from: Option<Timestamp>,
    /// End of a temporary display; `None` for a permanent rack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_to: Option<Timestamp>,
}
