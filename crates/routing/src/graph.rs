//! The walking graph the router searches, built from a snapshot.

use core_types::{Edge, Key, Level, Node, Snapshot};

/// The walking graph of one building, held in memory for the router.
///
/// It is built once from a [`Snapshot`] and then searched for many requests.
/// Node keys are turned into dense numbers, and every edge points to two
/// existing nodes. The graph holds every edge of the snapshot, closed ones
/// included; route profiles and closures filter edges at search time, so one
/// graph serves every profile. The separate elevator edges between
/// consecutive stops are replaced by one elevator ride between each pair of
/// stops of the same elevator (`docs/routing.md`, "Cost function").
#[derive(Debug, Clone)]
pub struct Graph {}

/// Errors that keep a snapshot from becoming a [`Graph`].
///
/// They cover the references the graph follows itself, so a snapshot that
/// was changed after [`Snapshot::validate`], or never validated, gives an
/// error instead of a panic.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GraphError {
    /// An edge points to a node that is not in the snapshot.
    #[error("edge {edge:?} points to unknown node {node:?}")]
    UnknownNode {
        /// The edge.
        edge: Key<Edge>,
        /// The node key it points to.
        node: Key<Node>,
    },
    /// A node is on a level that is not in the snapshot.
    #[error("node {node:?} is on unknown level {level:?}")]
    UnknownLevel {
        /// The node.
        node: Key<Node>,
        /// The level key it refers to.
        level: Key<Level>,
    },
    /// A `stairs` or `elevator` edge does not connect two stops of one
    /// vertical connector of the same kind, so its `time_per_m_s` (and, for an
    /// elevator, its `wait_time_s`) is not known.
    #[error("edge {edge:?} does not connect two stops of one connector of its kind")]
    VerticalEdgeWithoutConnector {
        /// The edge.
        edge: Key<Edge>,
    },
}

impl Graph {
    /// Builds the walking graph from the snapshot of one building.
    ///
    /// The rules within single objects that [`Snapshot::validate`] checks
    /// (unique keys, `cost_factor >= 1`, a positive `time_per_m_s`, ...) are
    /// assumed; call `validate` first on a snapshot that was built or changed
    /// by hand. The references the graph follows are checked here, so a broken
    /// snapshot gives an error and never a panic.
    ///
    /// # Arguments
    ///
    /// * `snapshot` - The snapshot of one building.
    ///
    /// # Returns
    ///
    /// The graph with every node and edge of the snapshot, and an elevator
    /// ride between each pair of stops of the same elevator.
    ///
    /// # Errors
    ///
    /// * [`GraphError::UnknownNode`] if an edge points to a node that is not in
    ///   the snapshot.
    /// * [`GraphError::UnknownLevel`] if a node is on a level that is not in
    ///   the snapshot.
    /// * [`GraphError::VerticalEdgeWithoutConnector`] if a `stairs` or
    ///   `elevator` edge does not connect two stops of one connector of the
    ///   same kind.
    ///
    /// # Preconditions
    ///
    /// * `snapshot` follows the rules of [`Snapshot::validate`].
    // Remove with the `todo!` below: the parameters are unused until then.
    #[allow(unused_variables)]
    pub fn from_snapshot(snapshot: &Snapshot) -> Result<Self, GraphError> {
        todo!("implemented by the implementer agent")
    }
}
