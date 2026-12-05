//! Checks `Graph::from_snapshot`: the graph accepts a valid building and
//! rejects the references it cannot follow, with an error instead of a panic.
//!
//! See `docs/conventions.md` (7.2: a `Graph` protects the rule that every edge
//! points to existing nodes) and `docs/data-model.md` ("Constraints in the
//! schema": a `stairs` or `elevator` edge connects two stops of one connector
//! of the same kind, so its `time_per_m_s` and `wait_time_s` are known).

#![allow(clippy::unwrap_used)]

mod common;

use common::{
    corridor, edge, elevator, flat_snapshot, junction, level, snapshot, stairwell, stop,
    test_building,
};
use core_types::{EdgeKind, Key};
use routing::{Graph, GraphError};

/// Checks that the test building becomes a graph.
#[test]
fn from_snapshot_accepts_test_building() {
    let snapshot = test_building();

    let result = Graph::from_snapshot(&snapshot);

    assert!(result.is_ok(), "{:?}", result.err());
}

/// Checks that an edge to a node that is not in the snapshot is an error.
#[test]
fn from_snapshot_rejects_edge_to_unknown_node() {
    let mut snapshot = flat_snapshot(vec![junction("a", "floor", 0.0, 0.0)], Vec::new());
    snapshot.edges.push(corridor("a-nowhere", "a", "nowhere"));

    let result = Graph::from_snapshot(&snapshot);

    assert_eq!(
        result.err(),
        Some(GraphError::UnknownNode {
            edge: Key::new("a-nowhere"),
            node: Key::new("nowhere"),
        })
    );
}

/// Checks that a node on a level that is not in the snapshot is an error.
#[test]
fn from_snapshot_rejects_node_on_unknown_level() {
    let mut snapshot = flat_snapshot(vec![junction("a", "floor", 0.0, 0.0)], Vec::new());
    snapshot.nodes.push(junction("b", "attic", 1.0, 0.0));

    let result = Graph::from_snapshot(&snapshot);

    assert_eq!(
        result.err(),
        Some(GraphError::UnknownLevel {
            node: Key::new("b"),
            level: Key::new("attic"),
        })
    );
}

/// Checks that a stairs edge between nodes that are not stops of a stairwell
/// is an error: its time per metre is not known.
#[test]
fn from_snapshot_rejects_stairs_between_junctions() {
    let snapshot = snapshot(
        vec![level("ground", 0.0, 0.0), level("first", 1.0, 3.5)],
        Vec::new(),
        vec![
            junction("down", "ground", 0.0, 0.0),
            junction("up", "first", 0.0, 0.0),
        ],
        vec![edge("climb", EdgeKind::Stairs, "down", "up")],
    );

    let result = Graph::from_snapshot(&snapshot);

    assert_eq!(
        result.err(),
        Some(GraphError::VerticalEdgeWithoutConnector {
            edge: Key::new("climb"),
        })
    );
}

/// Checks that an elevator edge between two stops of a stairwell is an
/// error: a stairwell has no waiting time.
#[test]
fn from_snapshot_rejects_elevator_between_stairwell_stops() {
    let snapshot = snapshot(
        vec![level("ground", 0.0, 0.0), level("first", 1.0, 3.5)],
        vec![stairwell("stairs", 4.0)],
        vec![
            stop("down", "ground", 0.0, 0.0, "stairs"),
            stop("up", "first", 0.0, 0.0, "stairs"),
        ],
        vec![edge("ride", EdgeKind::Elevator, "down", "up")],
    );

    let result = Graph::from_snapshot(&snapshot);

    assert_eq!(
        result.err(),
        Some(GraphError::VerticalEdgeWithoutConnector {
            edge: Key::new("ride"),
        })
    );
}

/// Checks that an elevator edge between stops of two different elevators is
/// an error.
#[test]
fn from_snapshot_rejects_elevator_between_two_elevators() {
    let snapshot = snapshot(
        vec![level("ground", 0.0, 0.0), level("first", 1.0, 3.5)],
        vec![elevator("east", 2.0, 10.0), elevator("west", 2.0, 10.0)],
        vec![
            stop("east-down", "ground", 0.0, 0.0, "east"),
            stop("west-up", "first", 0.0, 0.0, "west"),
        ],
        vec![edge("ride", EdgeKind::Elevator, "east-down", "west-up")],
    );

    let result = Graph::from_snapshot(&snapshot);

    assert_eq!(
        result.err(),
        Some(GraphError::VerticalEdgeWithoutConnector {
            edge: Key::new("ride"),
        })
    );
}
