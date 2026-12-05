//! Checks the cost of every kind of edge, in seconds, on small hand-made
//! snapshots where the arithmetic is visible.
//!
//! See `docs/routing.md` ("Cost function") and ADR 0008 (router cost model).
//! Most tests walk from `a` at (0, 0) to `b` at (6, 8): a planar length of
//! 10 m, so at 2 m/s the walking time is 5 s.

#![allow(clippy::unwrap_used)]

mod common;

use common::{
    assert_cost, corridor, door, edge, elevator, expect_found, flat_snapshot, junction, level,
    open_profile, route_edges, route_in, route_nodes, snapshot, stairwell, stop,
};
use core_types::{DoorType, Edge, EdgeKind, RouteProfile, Snapshot};

/// Returns a profile that walks 2 m/s, with door and elevator penalties that
/// show in the cost when they are added.
///
/// # Returns
///
/// The profile: 3 s for an automatic door, 7 s for a manual one, 5 s for an
/// elevator ride.
fn two_m_s_profile() -> RouteProfile {
    RouteProfile {
        walking_speed_m_s: 2.0,
        door_penalty_s: 3.0,
        manual_door_penalty_s: 7.0,
        elevator_penalty_s: 5.0,
        ..open_profile()
    }
}

/// Builds a flat snapshot with one edge from `a` (0, 0) to `b` (6, 8).
///
/// # Arguments
///
/// * `edge` - The edge between `a` and `b`.
///
/// # Returns
///
/// The snapshot.
fn ten_metres(edge: Edge) -> Snapshot {
    flat_snapshot(
        vec![
            junction("a", "floor", 0.0, 0.0),
            junction("b", "floor", 6.0, 8.0),
        ],
        vec![edge],
    )
}

/// Builds two levels, 3.5 m apart, joined by stairs of 4 s per metre.
///
/// # Arguments
///
/// * `up_x` - The x of the upper stop; the lower one is at (0, 0) and the
///   upper one at (`up_x`, 0).
///
/// # Returns
///
/// The snapshot, with stops `down` and `up` and the stairs edge `climb`.
fn stairs_snapshot(up_x: f64) -> Snapshot {
    snapshot(
        vec![level("ground", 0.0, 0.0), level("first", 1.0, 3.5)],
        vec![stairwell("stairs", 4.0)],
        vec![
            stop("down", "ground", 0.0, 0.0, "stairs"),
            stop("up", "first", up_x, 0.0, "stairs"),
        ],
        vec![edge("climb", EdgeKind::Stairs, "down", "up")],
    )
}

/// Builds an elevator with stops on three levels at 0, 4 and 8 m.
///
/// It takes 2 s per metre and has a 10 s wait. The stops `lift-0`, `lift-1`
/// and `lift-2` stand at (0, 0) on every level, joined by the elevator edges
/// `lift-0-1` and `lift-1-2`.
///
/// # Returns
///
/// The snapshot.
fn three_stop_elevator() -> Snapshot {
    snapshot(
        vec![
            level("level-0", 0.0, 0.0),
            level("level-1", 1.0, 4.0),
            level("level-2", 2.0, 8.0),
        ],
        vec![elevator("lift", 2.0, 10.0)],
        vec![
            stop("lift-0", "level-0", 0.0, 0.0, "lift"),
            stop("lift-1", "level-1", 0.0, 0.0, "lift"),
            stop("lift-2", "level-2", 0.0, 0.0, "lift"),
        ],
        vec![
            edge("lift-0-1", EdgeKind::Elevator, "lift-0", "lift-1"),
            edge("lift-1-2", EdgeKind::Elevator, "lift-1", "lift-2"),
        ],
    )
}

/// Checks that a corridor costs its length divided by the walking speed:
/// 10 m / 2 m/s = 5 s.
#[test]
fn find_route_costs_corridor_length_over_speed() {
    let snapshot = ten_metres(corridor("a-b", "a", "b"));

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &two_m_s_profile()));

    assert_cost(route.cost_s, 5.0);
}

/// Checks that the cost factor multiplies the walking time:
/// 10 m / 2 m/s × 1.5 = 7.5 s.
#[test]
fn find_route_multiplies_corridor_by_cost_factor() {
    let snapshot = ten_metres(Edge {
        cost_factor: 1.5,
        ..corridor("a-b", "a", "b")
    });

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &two_m_s_profile()));

    assert_cost(route.cost_s, 7.5);
}

/// Checks that a step costs like a corridor: 10 m / 2 m/s × 1.2 = 6 s.
#[test]
fn find_route_costs_step_as_walking_time() {
    let snapshot = ten_metres(Edge {
        cost_factor: 1.2,
        ..edge("a-b", EdgeKind::Step, "a", "b")
    });

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &two_m_s_profile()));

    assert_cost(route.cost_s, 6.0);
}

/// Checks that a ramp within one level costs like a corridor:
/// 10 m / 2 m/s × 2 = 10 s.
#[test]
fn find_route_costs_ramp_as_walking_time() {
    let snapshot = ten_metres(Edge {
        cost_factor: 2.0,
        slope_pct: 4.0,
        ..edge("a-b", EdgeKind::Ramp, "a", "b")
    });

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &two_m_s_profile()));

    assert_cost(route.cost_s, 10.0);
}

/// Checks that a ramp between levels costs its planar walking time only, with
/// no extra for the height: 10 m / 2 m/s = 5 s, although it climbs 0.8 m.
#[test]
fn find_route_costs_cross_level_ramp_as_planar_walking_time() {
    let snapshot = snapshot(
        vec![level("floor", 3.0, 10.5), level("mezzanine", 3.5, 11.3)],
        Vec::new(),
        vec![
            junction("a", "floor", 0.0, 0.0),
            junction("b", "mezzanine", 6.0, 8.0),
        ],
        vec![Edge {
            slope_pct: 8.0,
            ..edge("a-b", EdgeKind::Ramp, "a", "b")
        }],
    );

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &two_m_s_profile()));

    assert_cost(route.cost_s, 5.0);
}

/// Checks that an open door adds no penalty: 10 m / 2 m/s = 5 s.
#[test]
fn find_route_adds_nothing_for_open_door() {
    let snapshot = ten_metres(door("a-b", DoorType::Open, "a", "b"));

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &two_m_s_profile()));

    assert_cost(route.cost_s, 5.0);
}

/// Checks that an automatic door adds the profile's `door_penalty_s`:
/// 5 s + 3 s = 8 s.
#[test]
fn find_route_adds_door_penalty_for_automatic_door() {
    let snapshot = ten_metres(door("a-b", DoorType::Automatic, "a", "b"));

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &two_m_s_profile()));

    assert_cost(route.cost_s, 8.0);
}

/// Checks that a manual door adds the profile's `manual_door_penalty_s`:
/// 5 s + 7 s = 12 s.
#[test]
fn find_route_adds_manual_door_penalty_for_manual_door() {
    let snapshot = ten_metres(door("a-b", DoorType::Manual, "a", "b"));

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &two_m_s_profile()));

    assert_cost(route.cost_s, 12.0);
}

/// Checks that the cost factor multiplies only the walking time of a door,
/// not its penalty: 10 m / 2 m/s × 2 + 7 s = 17 s.
#[test]
fn find_route_adds_door_penalty_after_cost_factor() {
    let snapshot = ten_metres(Edge {
        cost_factor: 2.0,
        ..door("a-b", DoorType::Manual, "a", "b")
    });

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &two_m_s_profile()));

    assert_cost(route.cost_s, 17.0);
}

/// Checks that the costs of the edges along a route add up: corridor 5 s,
/// then an automatic door of 10 m, 5 s + 3 s, in total 13 s.
#[test]
fn find_route_adds_edge_costs_along_route() {
    let snapshot = flat_snapshot(
        vec![
            junction("a", "floor", 0.0, 0.0),
            junction("b", "floor", 6.0, 8.0),
            junction("c", "floor", 16.0, 8.0),
        ],
        vec![
            corridor("a-b", "a", "b"),
            door("b-c", DoorType::Automatic, "b", "c"),
        ],
    );

    let route = expect_found(route_in(&snapshot, &["a"], &["c"], &two_m_s_profile()));

    assert_cost(route.cost_s, 13.0);
}

/// Checks that stairs cost the time per metre times the height difference:
/// 4 s/m × 3.5 m = 14 s, more than walking 2 m at 2 m/s (1 s).
#[test]
fn find_route_costs_stairs_by_height_difference() {
    let snapshot = stairs_snapshot(2.0);

    let route = expect_found(route_in(&snapshot, &["down"], &["up"], &two_m_s_profile()));

    assert_cost(route.cost_s, 14.0);
}

/// Checks that going down the stairs costs the same as going up: 14 s.
#[test]
fn find_route_costs_stairs_down_like_up() {
    let snapshot = stairs_snapshot(2.0);

    let route = expect_found(route_in(&snapshot, &["up"], &["down"], &two_m_s_profile()));

    assert_cost(route.cost_s, 14.0);
}

/// Checks that stairs never cost less than walking their planar length:
/// 40 m at 2 m/s is 20 s, more than 4 s/m × 3.5 m = 14 s.
#[test]
fn find_route_costs_stairs_at_least_walking_time() {
    let snapshot = stairs_snapshot(40.0);

    let route = expect_found(route_in(&snapshot, &["down"], &["up"], &two_m_s_profile()));

    assert_cost(route.cost_s, 20.0);
}

/// Checks the cost of a ride between two neighbouring stops: wait 10 s,
/// 2 s/m × 4 m and the profile's penalty of 5 s, in total 23 s.
#[test]
fn find_route_costs_elevator_ride_with_wait_and_penalty() {
    let snapshot = three_stop_elevator();

    let route = expect_found(route_in(
        &snapshot,
        &["lift-0"],
        &["lift-1"],
        &two_m_s_profile(),
    ));

    assert_cost(route.cost_s, 23.0);
}

/// Checks that a ride passing a stop pays the wait and the penalty once:
/// 10 s + 2 s/m × 8 m + 5 s = 31 s, not 2 × 23 s = 46 s.
#[test]
fn find_route_pays_elevator_wait_once_per_ride() {
    let snapshot = three_stop_elevator();

    let route = expect_found(route_in(
        &snapshot,
        &["lift-0"],
        &["lift-2"],
        &two_m_s_profile(),
    ));

    assert_cost(route.cost_s, 31.0);
}

/// Checks that a ride down costs the same as a ride up: 31 s.
#[test]
fn find_route_costs_elevator_ride_down_like_up() {
    let snapshot = three_stop_elevator();

    let route = expect_found(route_in(
        &snapshot,
        &["lift-2"],
        &["lift-0"],
        &two_m_s_profile(),
    ));

    assert_cost(route.cost_s, 31.0);
}

/// Checks that a ride lists the stop it passes and both elevator edges.
#[test]
fn find_route_lists_every_stop_of_elevator_ride() {
    let snapshot = three_stop_elevator();

    let route = expect_found(route_in(
        &snapshot,
        &["lift-0"],
        &["lift-2"],
        &two_m_s_profile(),
    ));

    assert_eq!(
        (route_nodes(&route), route_edges(&route)),
        (
            vec!["lift-0", "lift-1", "lift-2"],
            vec!["lift-0-1", "lift-1-2"]
        )
    );
}

/// Checks that a ride never costs less than walking its planar length:
/// stops 40 m apart take 20 s at 2 m/s, more than 1 s + 1 s/m × 1 m + 5 s.
#[test]
fn find_route_costs_elevator_ride_at_least_walking_time() {
    let snapshot = snapshot(
        vec![level("ground", 0.0, 0.0), level("first", 1.0, 1.0)],
        vec![elevator("lift", 1.0, 1.0)],
        vec![
            stop("down", "ground", 0.0, 0.0, "lift"),
            stop("up", "first", 40.0, 0.0, "lift"),
        ],
        vec![edge("ride", EdgeKind::Elevator, "down", "up")],
    );

    let route = expect_found(route_in(&snapshot, &["down"], &["up"], &two_m_s_profile()));

    assert_cost(route.cost_s, 20.0);
}

/// Checks that the walking speed comes from the profile: the same 10 m
/// corridor takes 10 s at 1 m/s.
#[test]
fn find_route_takes_walking_speed_from_profile() {
    let snapshot = ten_metres(corridor("a-b", "a", "b"));

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &open_profile()));

    assert_cost(route.cost_s, 10.0);
}
