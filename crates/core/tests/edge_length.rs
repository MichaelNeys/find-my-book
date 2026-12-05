//! Checks `Snapshot::edge_length_m`: the walking length of an edge, which a
//! snapshot does not store but computes from the coordinates of its nodes.
//!
//! See `docs/data-model.md` ("Design rules": units in metres, one origin per
//! building; `length_m` is computed, not typed in).

#![allow(clippy::unwrap_used)]

use core_types::{Edge, EdgeKind, EdgeStatus, Key, Node, NodeKind, Snapshot};

/// The hand-made test building, embedded at compile time.
const TEST_BUILDING: &str = include_str!("../../../fixtures/test-building.json");

/// Tolerance for comparing lengths, in metres.
const TOLERANCE_M: f64 = 1e-9;

/// Reads the test building.
///
/// # Returns
///
/// The snapshot of the test building.
fn test_building() -> Snapshot {
    Snapshot::from_json(TEST_BUILDING).unwrap()
}

/// Builds a junction node on floor 2 of the test building.
///
/// # Arguments
///
/// * `key` - The key of the node.
/// * `x` - Distance east of the origin, in metres.
/// * `y` - Distance north of the origin, in metres.
///
/// # Returns
///
/// The node.
fn junction(key: &str, x: f64, y: f64) -> Node {
    Node {
        key: Key::new(key),
        level: Key::new("floor-2"),
        x,
        y,
        kind: NodeKind::Junction,
        label: None,
        connector: None,
    }
}

/// Builds an open corridor edge between two nodes.
///
/// # Arguments
///
/// * `from_node` - The key of the start node.
/// * `to_node` - The key of the end node.
///
/// # Returns
///
/// The edge.
fn corridor(from_node: &str, to_node: &str) -> Edge {
    Edge {
        key: Key::new(format!("{from_node}-{to_node}")),
        from_node: Key::new(from_node),
        to_node: Key::new(to_node),
        kind: EdgeKind::Corridor,
        length_override_m: None,
        width_m: 1.5,
        step_count: 0,
        slope_pct: 0.0,
        door_type: None,
        one_way: false,
        cost_factor: 1.0,
        status: EdgeStatus::Open,
    }
}

/// Returns the edge of the test building with the given key.
///
/// # Arguments
///
/// * `snapshot` - The snapshot that holds the edge.
/// * `key` - The key of the edge.
///
/// # Returns
///
/// A copy of the edge.
///
/// # Panics
///
/// Panics if the snapshot has no edge with that key.
fn edge(snapshot: &Snapshot, key: &str) -> Edge {
    snapshot
        .edges
        .iter()
        .find(|edge| edge.key.as_str() == key)
        .unwrap()
        .clone()
}

/// Checks that a corridor from (0, 0) to (3, 4) is 5 m long.
#[test]
fn edge_length_m_is_straight_line_distance() {
    let mut snapshot = test_building();
    snapshot.nodes.push(junction("origin", 0.0, 0.0));
    snapshot.nodes.push(junction("three-four", 3.0, 4.0));
    let edge = corridor("origin", "three-four");

    let length_m = snapshot.edge_length_m(&edge).unwrap();

    assert!((length_m - 5.0).abs() < TOLERANCE_M, "{length_m}");
}

/// Checks that the elevation of the levels is ignored: two stops of the lift
/// at (2, 9) on floors 2 and 3 are 0 m apart.
#[test]
fn edge_length_m_ignores_level_elevation() {
    let snapshot = test_building();
    let lift = edge(&snapshot, "lift-2-3");

    let length_m = snapshot.edge_length_m(&lift).unwrap();

    assert!(length_m.abs() < TOLERANCE_M, "{length_m}");
}

/// Checks that `length_override_m` does not change the computed length.
#[test]
fn edge_length_m_ignores_length_override() {
    let snapshot = test_building();
    let mut lift = edge(&snapshot, "lift-2-3");
    lift.length_override_m = Some(6.5);

    let length_m = snapshot.edge_length_m(&lift).unwrap();

    assert!(length_m.abs() < TOLERANCE_M, "{length_m}");
}

/// Checks that an edge to a node that is not in the snapshot has no length.
#[test]
fn edge_length_m_rejects_unknown_node() {
    let snapshot = test_building();
    let edge = corridor("f2-lobby", "nowhere");

    let length_m = snapshot.edge_length_m(&edge);

    assert_eq!(length_m, None);
}
