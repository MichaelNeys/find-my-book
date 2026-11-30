//! Named areas on a level.

use serde::{Deserialize, Serialize};

use crate::key::Key;
use crate::level::Level;
use crate::point::Point;

/// What a zone is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneKind {
    /// The main walkway that the aisles branch off.
    MainAisle,
    /// A room, such as a reading room.
    Room,
    /// The area of a stairwell.
    Stairwell,
    /// The area of an elevator shaft.
    ElevatorShaft,
}

/// An area on a level; helps with drawing and with proposing nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    /// The level the zone is on.
    pub level: Key<Level>,
    /// What the zone is used for.
    pub kind: ZoneKind,
    /// Corners of the zone, in order.
    pub polygon: Vec<Point>,
    /// Name the visitor sees, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}
