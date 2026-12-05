//! The walking graph the router searches, built from a snapshot.

// The search that reads the graph is the next step of issue #11.
#![expect(dead_code, reason = "read by the search, which is not written yet")]

mod ride;

use std::collections::HashMap;

use core_types::{
    ConnectorKind, Edge, EdgeKind, Key, Level, Node, Point, Snapshot, VerticalConnector,
};

pub(crate) use ride::Ride;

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
pub struct Graph {
    /// The nodes; a node's number is its index.
    nodes: Vec<GraphNode>,
    /// The number of each node, by key.
    node_numbers: HashMap<Key<Node>, usize>,
    /// The edges, in the order of the snapshot; an edge's number is its index.
    edges: Vec<GraphEdge>,
    /// The elevator rides; a ride's number is its index.
    rides: Vec<Ride>,
    /// For each node, the arcs that leave it.
    arcs_from: Vec<Vec<Arc>>,
}

/// A node of the [`Graph`], with what the search needs of it.
#[derive(Debug, Clone)]
pub(crate) struct GraphNode {
    /// The key of the node in the snapshot.
    pub(crate) key: Key<Node>,
    /// Its position in the plane, in metres from the building's origin.
    pub(crate) position: Point,
    /// The `elevation_m` of its level, in metres.
    pub(crate) elevation_m: f64,
}

/// An edge of the [`Graph`], with its nodes as numbers.
#[derive(Debug, Clone)]
pub(crate) struct GraphEdge {
    /// The edge as the snapshot holds it.
    pub(crate) edge: Edge,
    /// The number of `edge.from_node`.
    pub(crate) from: usize,
    /// The number of `edge.to_node`.
    pub(crate) to: usize,
    /// The planar length between both nodes, in metres; `length_override_m`
    /// plays no part (`docs/routing.md`, "Cost function").
    pub(crate) length_m: f64,
    /// For a `stairs` or `elevator` edge, the connector whose stops it joins;
    /// `None` for every other kind.
    pub(crate) connector: Option<Key<VerticalConnector>>,
    /// For a `stairs` or `elevator` edge, the `time_per_m_s` of its
    /// connector, in seconds per metre of height difference; `None` for
    /// every other kind.
    pub(crate) time_per_m_s: Option<f64>,
}

/// One way the search can leave a node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Arc {
    /// The number of the node it leads to.
    pub(crate) to: usize,
    /// What it walks.
    pub(crate) via: Via,
}

/// What an [`Arc`] walks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Via {
    /// An edge other than an elevator edge, by number.
    Edge(usize),
    /// An elevator ride, by number.
    Ride {
        /// The number of the ride.
        ride: usize,
        /// Whether the ride is taken from its last stop to its first.
        is_reversed: bool,
    },
}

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
    pub fn from_snapshot(snapshot: &Snapshot) -> Result<Self, GraphError> {
        let nodes = graph_nodes(snapshot)?;
        let node_numbers = nodes
            .iter()
            .enumerate()
            .map(|(number, node)| (node.key.clone(), number))
            .collect();
        let mut graph = Self {
            arcs_from: vec![Vec::new(); nodes.len()],
            nodes,
            node_numbers,
            edges: Vec::new(),
            rides: Vec::new(),
        };
        let connectors: HashMap<&Key<VerticalConnector>, &VerticalConnector> = snapshot
            .vertical_connectors
            .iter()
            .map(|connector| (&connector.key, connector))
            .collect();
        for edge in &snapshot.edges {
            let graph_edge = graph.graph_edge(edge, snapshot, &connectors)?;
            graph.edges.push(graph_edge);
        }
        graph.add_edge_arcs();
        for connector in &snapshot.vertical_connectors {
            graph.add_rides(connector);
        }
        Ok(graph)
    }

    /// Returns the number of a node.
    ///
    /// # Arguments
    ///
    /// * `key` - The key of the node.
    ///
    /// # Returns
    ///
    /// Its number, or `None` if the graph has no node with that key.
    pub(crate) fn node_number(&self, key: &Key<Node>) -> Option<usize> {
        self.node_numbers.get(key).copied()
    }

    /// Returns the number of nodes.
    ///
    /// # Returns
    ///
    /// The number of nodes; node numbers run from 0 up to it.
    pub(crate) fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Returns a node.
    ///
    /// # Arguments
    ///
    /// * `number` - The number of the node.
    ///
    /// # Returns
    ///
    /// The node.
    ///
    /// # Panics
    ///
    /// Panics if `number` is not below [`Graph::node_count`].
    pub(crate) fn node(&self, number: usize) -> &GraphNode {
        &self.nodes[number]
    }

    /// Returns an edge.
    ///
    /// # Arguments
    ///
    /// * `number` - The number of the edge, as an [`Arc`] or a [`Ride`] holds
    ///   it.
    ///
    /// # Returns
    ///
    /// The edge.
    ///
    /// # Panics
    ///
    /// Panics if `number` is not the number of an edge of this graph.
    pub(crate) fn edge(&self, number: usize) -> &GraphEdge {
        &self.edges[number]
    }

    /// Returns an elevator ride.
    ///
    /// # Arguments
    ///
    /// * `number` - The number of the ride, as an [`Arc`] holds it.
    ///
    /// # Returns
    ///
    /// The ride.
    ///
    /// # Panics
    ///
    /// Panics if `number` is not the number of a ride of this graph.
    pub(crate) fn ride(&self, number: usize) -> &Ride {
        &self.rides[number]
    }

    /// Returns the arcs that leave a node.
    ///
    /// A two-way edge leaves both its nodes, a `one_way` edge only its
    /// `from_node`. Elevator edges only appear inside rides.
    ///
    /// # Arguments
    ///
    /// * `number` - The number of the node.
    ///
    /// # Returns
    ///
    /// The arcs, closed and excluded ones included.
    ///
    /// # Panics
    ///
    /// Panics if `number` is not below [`Graph::node_count`].
    pub(crate) fn arcs_from(&self, number: usize) -> &[Arc] {
        &self.arcs_from[number]
    }

    /// Turns a snapshot edge into a graph edge.
    ///
    /// # Arguments
    ///
    /// * `edge` - The edge of the snapshot.
    /// * `snapshot` - The snapshot it comes from.
    /// * `connectors` - The vertical connectors of the snapshot, by key.
    ///
    /// # Returns
    ///
    /// The edge with its node numbers, length and connector time.
    ///
    /// # Errors
    ///
    /// * [`GraphError::UnknownNode`] if a node of the edge is not in the graph.
    /// * [`GraphError::VerticalEdgeWithoutConnector`] if a `stairs` or
    ///   `elevator` edge does not join two stops of one connector of its kind.
    fn graph_edge(
        &self,
        edge: &Edge,
        snapshot: &Snapshot,
        connectors: &HashMap<&Key<VerticalConnector>, &VerticalConnector>,
    ) -> Result<GraphEdge, GraphError> {
        let from = self.known_node(edge, &edge.from_node)?;
        let to = self.known_node(edge, &edge.to_node)?;
        let (from_position, to_position) = (self.nodes[from].position, self.nodes[to].position);
        let (connector, time_per_m_s) = match edge.kind {
            EdgeKind::Stairs | EdgeKind::Elevator => {
                let connector = edge_connector(edge, snapshot, connectors)?;
                (Some(connector.key.clone()), connector.time_per_m_s)
            }
            _ => (None, None),
        };
        Ok(GraphEdge {
            edge: edge.clone(),
            from,
            to,
            length_m: (to_position.x - from_position.x).hypot(to_position.y - from_position.y),
            connector,
            time_per_m_s,
        })
    }

    /// Returns the number of a node an edge points to.
    ///
    /// # Arguments
    ///
    /// * `edge` - The edge, for the error.
    /// * `node` - The key of the node.
    ///
    /// # Returns
    ///
    /// The number of the node.
    ///
    /// # Errors
    ///
    /// * [`GraphError::UnknownNode`] if the graph has no node with that key.
    fn known_node(&self, edge: &Edge, node: &Key<Node>) -> Result<usize, GraphError> {
        self.node_number(node)
            .ok_or_else(|| GraphError::UnknownNode {
                edge: edge.key.clone(),
                node: node.clone(),
            })
    }

    /// Adds the arcs of every edge that is not an elevator edge.
    ///
    /// # Postconditions
    ///
    /// * Every such edge leaves its `from_node`, and its `to_node` too unless
    ///   it is `one_way`.
    fn add_edge_arcs(&mut self) {
        for (number, graph_edge) in self.edges.iter().enumerate() {
            if graph_edge.edge.kind == EdgeKind::Elevator {
                continue;
            }
            let via = Via::Edge(number);
            self.arcs_from[graph_edge.from].push(Arc {
                to: graph_edge.to,
                via,
            });
            if !graph_edge.edge.one_way {
                self.arcs_from[graph_edge.to].push(Arc {
                    to: graph_edge.from,
                    via,
                });
            }
        }
    }
}

/// Builds the nodes of the graph, in the order of the snapshot.
///
/// # Arguments
///
/// * `snapshot` - The snapshot of one building.
///
/// # Returns
///
/// The nodes, with their position and the elevation of their level.
///
/// # Errors
///
/// * [`GraphError::UnknownLevel`] if a node is on a level that is not in the
///   snapshot.
fn graph_nodes(snapshot: &Snapshot) -> Result<Vec<GraphNode>, GraphError> {
    let elevations_m: HashMap<&Key<Level>, f64> = snapshot
        .levels
        .iter()
        .map(|level| (&level.key, level.elevation_m))
        .collect();
    snapshot
        .nodes
        .iter()
        .map(|node| {
            let elevation_m =
                *elevations_m
                    .get(&node.level)
                    .ok_or_else(|| GraphError::UnknownLevel {
                        node: node.key.clone(),
                        level: node.level.clone(),
                    })?;
            Ok(GraphNode {
                key: node.key.clone(),
                position: Point {
                    x: node.x,
                    y: node.y,
                },
                elevation_m,
            })
        })
        .collect()
}

/// Returns the connector whose stops a `stairs` or `elevator` edge joins.
///
/// # Arguments
///
/// * `edge` - The edge; both its nodes are in `snapshot`.
/// * `snapshot` - The snapshot it comes from.
/// * `connectors` - The vertical connectors of the snapshot, by key.
///
/// # Returns
///
/// The connector, which has the kind of the edge, a `time_per_m_s` and, for
/// an elevator, a `wait_time_s`.
///
/// # Errors
///
/// * [`GraphError::VerticalEdgeWithoutConnector`] if the two nodes are not
///   stops of one connector, the connector is not in the snapshot, is of
///   another kind, or lacks the times the cost function needs.
fn edge_connector<'a>(
    edge: &Edge,
    snapshot: &Snapshot,
    connectors: &HashMap<&Key<VerticalConnector>, &'a VerticalConnector>,
) -> Result<&'a VerticalConnector, GraphError> {
    let stop_of = |key: &Key<Node>| {
        snapshot
            .nodes
            .iter()
            .find(|node| node.key == *key)
            .and_then(|node| node.connector.as_ref())
    };
    let connector = match (stop_of(&edge.from_node), stop_of(&edge.to_node)) {
        (Some(from), Some(to)) if from == to => connectors.get(from).copied(),
        _ => None,
    };
    let is_of_kind = |connector: &&VerticalConnector| match edge.kind {
        EdgeKind::Stairs => {
            connector.kind == ConnectorKind::Stairs && connector.time_per_m_s.is_some()
        }
        EdgeKind::Elevator => {
            connector.kind == ConnectorKind::Elevator
                && connector.time_per_m_s.is_some()
                && connector.wait_time_s.is_some()
        }
        _ => false,
    };
    connector
        .filter(is_of_kind)
        .ok_or_else(|| GraphError::VerticalEdgeWithoutConnector {
            edge: edge.key.clone(),
        })
}
