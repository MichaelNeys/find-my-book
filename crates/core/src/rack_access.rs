//! Where a visitor stands in front of a rack.

use serde::{Deserialize, Serialize};

use crate::key::Key;
use crate::node::Node;
use crate::rack::Rack;

/// An access point: a node in the walking graph from which a rack is reached.
///
/// An ordinary rack has one; a table or display has one per free side.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RackAccess {
    /// The rack that is reached.
    pub rack: Key<Rack>,
    /// The node where the visitor stands.
    pub node: Key<Node>,
    /// Which side this is, if the rack has several ("north").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}
