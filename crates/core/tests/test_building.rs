//! Checks that the hand-made test building has what the router tests need.
//!
//! See `docs/routing.md` ("Testing") for the cases these features serve.

#![allow(clippy::unwrap_used)]

use std::collections::HashSet;

use core_types::{ConnectorKind, EdgeKind, NodeKind, RackKind, Snapshot};

/// The hand-made test building, embedded at compile time.
const TEST_BUILDING: &str = include_str!("../../../fixtures/test-building.json");

/// Reads the test building.
///
/// # Returns
///
/// The snapshot of the test building.
fn test_building() -> Snapshot {
    Snapshot::from_json(TEST_BUILDING).unwrap()
}

/// Checks that the test building loads and passes every check.
#[test]
fn fixture_test_building_is_valid() {
    let result = Snapshot::from_json(TEST_BUILDING);

    assert!(result.is_ok(), "{result:?}");
}

/// Checks that the test building has three floors and a mezzanine at 3.5.
#[test]
fn fixture_test_building_has_mezzanine_between_floors() {
    let snapshot = test_building();

    let mut ordinals: Vec<f64> = snapshot
        .levels
        .iter()
        .map(|level| level.ordinal.value())
        .collect();
    ordinals.sort_by(f64::total_cmp);

    assert_eq!(ordinals, [2.0, 3.0, 3.5, 4.0]);
}

/// Checks that the test building has stairs, an elevator and a ramp.
#[test]
fn fixture_test_building_has_every_connector_kind() {
    let snapshot = test_building();

    let kinds: HashSet<ConnectorKind> = snapshot
        .vertical_connectors
        .iter()
        .map(|connector| connector.kind)
        .collect();

    assert_eq!(
        kinds,
        HashSet::from([
            ConnectorKind::Stairs,
            ConnectorKind::Elevator,
            ConnectorKind::Ramp
        ])
    );
}

/// Checks that the elevator skips the mezzanine, so a wheelchair needs the ramp.
#[test]
fn fixture_test_building_elevator_skips_mezzanine() {
    let snapshot = test_building();

    let elevator_stop_levels: HashSet<&str> = snapshot
        .nodes
        .iter()
        .filter(|node| {
            node.connector
                .as_ref()
                .is_some_and(|key| key.as_str() == "lift")
        })
        .map(|node| node.level.as_str())
        .collect();

    assert_eq!(
        elevator_stop_levels,
        HashSet::from(["floor-2", "floor-3", "floor-4"])
    );
}

/// Checks that the test building has a step in a corridor as its own edge.
#[test]
fn fixture_test_building_has_step_edge() {
    let snapshot = test_building();

    let steps = snapshot
        .edges
        .iter()
        .filter(|edge| edge.kind == EdgeKind::Step)
        .count();

    assert_eq!(steps, 1);
}

/// Checks that the test building has a head rack.
#[test]
fn fixture_test_building_has_head_rack() {
    let snapshot = test_building();

    let has_head_rack = snapshot
        .racks
        .iter()
        .any(|rack| rack.kind == RackKind::HeadRack);

    assert!(has_head_rack);
}

/// Checks that the table can be reached from more than one side.
#[test]
fn fixture_test_building_table_has_several_access_points() {
    let snapshot = test_building();
    let table = snapshot
        .racks
        .iter()
        .find(|rack| rack.kind == RackKind::Table)
        .unwrap();

    let access_points = snapshot
        .rack_accesses
        .iter()
        .filter(|access| access.rack == table.key)
        .count();

    assert!(access_points >= 2);
}

/// Checks that every access point uses a node of kind `access_point`.
#[test]
fn fixture_test_building_access_points_are_access_nodes() {
    let snapshot = test_building();

    let all_access_nodes = snapshot.rack_accesses.iter().all(|access| {
        snapshot
            .nodes
            .iter()
            .any(|node| node.key == access.node && node.kind == NodeKind::AccessPoint)
    });

    assert!(all_access_nodes);
}

/// Checks that the test building has exactly one temporary placement.
#[test]
fn fixture_test_building_has_temporary_placement() {
    let snapshot = test_building();

    let temporary = snapshot
        .placements
        .iter()
        .filter(|placement| placement.valid_from.is_some() && placement.valid_to.is_some())
        .count();

    assert_eq!(temporary, 1);
}

/// Checks that the test building has the three route profiles.
#[test]
fn fixture_test_building_has_route_profiles() {
    let snapshot = test_building();

    let names: Vec<&str> = snapshot
        .route_profiles
        .iter()
        .map(|profile| profile.name.as_str())
        .collect();

    assert_eq!(names, ["default", "wheelchair", "step_free"]);
}

/// Checks that the stairs and the lift have the times per metre of ADR 0008,
/// only the lift has a wait, and the ramp has neither.
#[test]
fn fixture_test_building_has_connector_times() {
    let snapshot = test_building();

    let times: Vec<(&str, Option<f64>, Option<f64>)> = snapshot
        .vertical_connectors
        .iter()
        .map(|connector| {
            (
                connector.key.as_str(),
                connector.time_per_m_s,
                connector.wait_time_s,
            )
        })
        .collect();

    assert_eq!(
        times,
        [
            ("main-stairs", Some(4.3), None),
            ("lift", Some(2.3), Some(20.0)),
            ("mezzanine-ramp", None, None)
        ]
    );
}

/// Checks that every profile has the automatic and manual door penalties of ADR 0008.
#[test]
fn fixture_test_building_has_door_penalties() {
    let snapshot = test_building();

    let penalties: Vec<(&str, f64, f64)> = snapshot
        .route_profiles
        .iter()
        .map(|profile| {
            (
                profile.name.as_str(),
                profile.door_penalty_s,
                profile.manual_door_penalty_s,
            )
        })
        .collect();

    assert_eq!(
        penalties,
        [
            ("default", 2.0, 4.0),
            ("wheelchair", 2.0, 15.0),
            ("step_free", 2.0, 8.0)
        ]
    );
}
