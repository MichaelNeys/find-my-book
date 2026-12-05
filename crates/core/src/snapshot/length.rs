//! Walking lengths that a snapshot leaves out, computed from node coordinates.
//!
//! A snapshot does not store `edge.length_m`: it follows from the coordinates
//! of the edge's two nodes (`docs/data-model.md`, "Design rules").

use super::Snapshot;
use crate::edge::Edge;
use crate::key::Key;
use crate::node::Node;
use crate::point::Point;

impl Snapshot {
    /// Returns the walking length of an edge, computed from its two nodes.
    ///
    /// The length is the straight-line distance in the plane between the two
    /// nodes. All levels of a building share one (x, y) origin, so the
    /// elevation of the levels is ignored: two stops of one elevator have
    /// length 0. `edge.length_override_m` is ignored too; this is the value of
    /// the `length_m` column, which is always computed.
    ///
    /// # Arguments
    ///
    /// * `edge` - The edge; its nodes are looked up in `self.nodes` by key. The
    ///   edge itself does not have to be in `self.edges`.
    ///
    /// # Returns
    ///
    /// The length in metres, or `None` if `edge.from_node` or `edge.to_node`
    /// is not the key of a node in the snapshot.
    pub fn edge_length_m(&self, edge: &Edge) -> Option<f64> {
        let from = self.node(&edge.from_node)?;
        let to = self.node(&edge.to_node)?;
        let from = Point {
            x: from.x,
            y: from.y,
        };
        Some(from.distance_m(&Point { x: to.x, y: to.y }))
    }

    /// Returns the node with the given key.
    ///
    /// # Arguments
    ///
    /// * `key` - The key of the node.
    ///
    /// # Returns
    ///
    /// The node, or `None` if the snapshot has no node with that key.
    fn node(&self, key: &Key<Node>) -> Option<&Node> {
        self.nodes.iter().find(|node| node.key == *key)
    }
}
