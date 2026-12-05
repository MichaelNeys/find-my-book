//! A route the router found: the nodes and edges to walk, and its cost.

use core_types::{Edge, Key, Node};

/// A walkable path from a start node to a goal node.
///
/// An elevator ride appears as the elevator edges it passes, with every stop
/// in between in `nodes`, so directions and the map can show each stop.
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    /// The nodes in walking order, from the start to the goal; a route whose
    /// start is also a goal has only that node.
    pub nodes: Vec<Key<Node>>,
    /// The edges in walking order; `edges[i]` connects `nodes[i]` and
    /// `nodes[i + 1]`.
    pub edges: Vec<Key<Edge>>,
    /// Total cost of the route in seconds, per the cost function of
    /// `docs/routing.md`.
    pub cost_s: f64,
}
