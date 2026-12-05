//! Connections in the walking graph.

use serde::{Deserialize, Serialize};

use crate::key::Key;
use crate::node::Node;

/// What kind of connection an edge is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    /// An ordinary walkable connection.
    Corridor,
    /// A passage through a door.
    Door,
    /// One or a few steps within a level.
    Step,
    /// Stairs between levels.
    Stairs,
    /// A sloped connection, within or between levels.
    Ramp,
    /// A ride between two stops of one elevator.
    Elevator,
}

/// How a door opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DoorType {
    /// Always open.
    Open,
    /// Opens by itself.
    Automatic,
    /// Has to be pushed or pulled.
    Manual,
}

/// Whether an edge can be used at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeStatus {
    /// Usable.
    #[default]
    Open,
    /// Not usable until it is opened again.
    Closed,
}

/// A connection between two nodes in the walking graph.
///
/// It carries the physical properties that route profiles look at. The walking length is not stored: it follows from the coordinates of both
/// nodes (`docs/data-model.md`, "Design rules"), except for
/// stairs and elevators with a `length_override_m`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    /// Identifies the edge.
    pub key: Key<Edge>,
    /// The node the edge starts at.
    pub from_node: Key<Node>,
    /// The node the edge ends at.
    pub to_node: Key<Node>,
    /// What kind of connection it is.
    pub kind: EdgeKind,
    /// Walking length in metres for stairs and elevators, when it differs
    /// from the straight line between the nodes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_override_m: Option<f64>,
    /// Effective width in metres.
    pub width_m: f64,
    /// Number of steps; more than 0 exactly for `step` and `stairs` edges.
    #[serde(default)]
    pub step_count: u32,
    /// Slope in percent; 0 when flat.
    #[serde(default)]
    pub slope_pct: f64,
    /// How the door opens; set exactly on `door` edges.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub door_type: Option<DoorType>,
    /// Whether the edge may only be walked from `from_node` to `to_node`.
    #[serde(default)]
    pub one_way: bool,
    /// Multiplies the walking time; at least 1.
    #[serde(default = "default_cost_factor")]
    pub cost_factor: f64,
    /// Whether the edge can be used at all.
    #[serde(default)]
    pub status: EdgeStatus,
}

/// Returns the cost factor of an edge that does not state one.
///
/// # Returns
///
/// `1.0`: walking takes as long as the length and speed say.
fn default_cost_factor() -> f64 {
    1.0
}
