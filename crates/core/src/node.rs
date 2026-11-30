//! Points in the walking graph.

use serde::{Deserialize, Serialize};

use crate::key::Key;
use crate::level::Level;
use crate::vertical_connector::VerticalConnector;

/// What a node stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    /// Where walkways meet or turn.
    Junction,
    /// A way into the building.
    Entrance,
    /// A door.
    Door,
    /// Where a visitor stands in front of a rack.
    AccessPoint,
    /// A stop of a stairwell, elevator or ramp on one level.
    Connector,
}

/// A point in the walking graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// Identifies the node.
    pub key: Key<Node>,
    /// The level the node is on.
    pub level: Key<Level>,
    /// Distance east of the origin, in metres.
    pub x: f64,
    /// Distance north of the origin, in metres.
    pub y: f64,
    /// What the node stands for.
    pub kind: NodeKind,
    /// Name for directions, such as "Main entrance".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The connector this stop belongs to; set exactly on connector nodes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connector: Option<Key<VerticalConnector>>,
}
