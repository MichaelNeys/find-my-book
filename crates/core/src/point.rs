//! Positions in the building's coordinate system.

use serde::{Deserialize, Serialize};

/// A position on a level, in metres from the building's origin.
///
/// All levels of a building share one origin, so the same point on two
/// floors lies exactly above each other.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    /// Distance east of the origin, in metres.
    pub x: f64,
    /// Distance north of the origin, in metres.
    pub y: f64,
}

impl Point {
    /// Returns the straight-line distance in the plane to another point.
    ///
    /// # Arguments
    ///
    /// * `other` - The other point, in the same building.
    ///
    /// # Returns
    ///
    /// The distance in metres; at least 0.
    pub fn distance_m(&self, other: &Point) -> f64 {
        (other.x - self.x).hypot(other.y - self.y)
    }
}

/// A corner of an outline or a wall, and the shape of the segment after it.
///
/// `bulge` is 0 for a straight segment; any other value makes the segment to
/// the next vertex an arc, as in DXF polylines (see `docs/editor.md`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vertex {
    /// Distance east of the origin, in metres.
    pub x: f64,
    /// Distance north of the origin, in metres.
    pub y: f64,
    /// Arc of the segment to the next vertex; 0 for a straight segment.
    #[serde(default)]
    pub bulge: f64,
}
