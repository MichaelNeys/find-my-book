//! Walls on a level.

use serde::{Deserialize, Serialize};

use crate::key::Key;
use crate::level::Level;
use crate::point::Vertex;

/// What kind of wall it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallKind {
    /// Part of the building's outer shell.
    Exterior,
    /// A wall inside the building.
    Interior,
}

/// A wall, straight or curved, drawn as a path of vertices.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wall {
    /// The level the wall stands on.
    pub level: Key<Level>,
    /// The wall's path.
    pub path: Vec<Vertex>,
    /// Thickness in metres.
    pub thickness_m: f64,
    /// Outer or inner wall.
    pub kind: WallKind,
}
