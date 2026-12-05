//! Checks a few routes on the hand-made test building in `fixtures/`, with
//! its own route profiles.
//!
//! See `docs/routing.md` ("Testing": a step in a corridor blocks the
//! wheelchair profile, a parallel ramp lifts that), `docs/data-model.md`
//! ("Vertical connections") and `docs/development.md` ("Test data": the ramp
//! next to the step). The full suite on the test building is issue #14.

#![allow(clippy::unwrap_used)]

mod common;

use common::{
    assert_cost, edge, expect_blocked, expect_found, profile_named, route_edges, route_in,
    route_nodes, test_building,
};
use core_types::{Edge, EdgeKind};

/// Checks that a wheelchair reaches the mezzanine stacks by the lift to
/// floor 3 and the ramp, and what that costs at 1.0 m/s.
#[test]
fn find_route_takes_wheelchair_to_mezzanine_over_ramp() {
    let snapshot = test_building();
    let wheelchair = profile_named(&snapshot, "wheelchair");

    let route = expect_found(route_in(
        &snapshot,
        &["f2-entrance"],
        &["m-stacks"],
        &wheelchair,
    ));

    assert_eq!(
        route_nodes(&route),
        [
            "f2-entrance",
            "f2-lobby",
            "f2-west",
            "f2-lift",
            "f3-lift",
            "f3-ramp",
            "m-ramp",
            "m-stacks",
        ]
    );
}

/// Checks the cost of the wheelchair route to the mezzanine stacks.
///
/// Automatic door 3 m + 2 s; corridors 10 m and 6 m; lift from floor 2
/// (7.0 m) to floor 3 (10.5 m): 20 s + 2.3 s/m × 3.5 m + 0 s; corridor 1 m;
/// ramp √325 m; corridor √65 m; all at 1.0 m/s.
#[test]
fn find_route_costs_wheelchair_route_to_mezzanine() {
    let snapshot = test_building();
    let wheelchair = profile_named(&snapshot, "wheelchair");
    let expected_s =
        (3.0 + 2.0) + 10.0 + 6.0 + (20.0 + 2.3 * 3.5) + 1.0 + 325_f64.sqrt() + 65_f64.sqrt();

    let route = expect_found(route_in(
        &snapshot,
        &["f2-entrance"],
        &["m-stacks"],
        &wheelchair,
    ));

    assert_cost(route.cost_s, expected_s);
}

/// Checks that the default profile takes the main stairs to the mezzanine:
/// faster than the lift with its 20 s wait and 30 s penalty.
#[test]
fn find_route_takes_default_profile_to_mezzanine_over_stairs() {
    let snapshot = test_building();
    let default = profile_named(&snapshot, "default");

    let route = expect_found(route_in(
        &snapshot,
        &["f2-entrance"],
        &["m-stacks"],
        &default,
    ));

    assert_eq!(
        route_edges(&route),
        [
            "f2-entrance-door",
            "f2-lobby-step",
            "f2-step",
            "f2-step-east-display",
            "f2-display-east",
            "f2-east-stairs",
            "stairs-2-3",
            "stairs-3-m",
            "m-stairs-ramp",
            "m-ramp-stacks",
        ]
    );
}

/// Checks the cost of the default route to the mezzanine stacks.
///
/// Walking 3 + 4 + 1 + 2.5 + 2.5 + 7 m on floor 2 and √5 + √65 m on the
/// mezzanine at 1.3 m/s; the automatic door 2 s; stairs at 4.3 s/m from
/// 7.0 m to 10.5 m and from 10.5 m to 11.3 m.
#[test]
fn find_route_costs_default_route_to_mezzanine() {
    let snapshot = test_building();
    let default = profile_named(&snapshot, "default");
    let walking_m = 20.0 + 5_f64.sqrt() + 65_f64.sqrt();
    let expected_s = walking_m / 1.3 + 2.0 + 4.3 * 3.5 + 4.3 * 0.8;

    let route = expect_found(route_in(
        &snapshot,
        &["f2-entrance"],
        &["m-stacks"],
        &default,
    ));

    assert_cost(route.cost_s, expected_s);
}

/// Checks that the step on floor 2 blocks the wheelchair route to the
/// display case behind it, and that the step is the edge reported.
#[test]
fn find_route_reports_step_blocking_wheelchair_to_display() {
    let snapshot = test_building();
    let wheelchair = profile_named(&snapshot, "wheelchair");

    let (fallback, blocking) = expect_blocked(route_in(
        &snapshot,
        &["f2-entrance"],
        &["f2-display"],
        &wheelchair,
    ));

    assert_eq!(
        (route_nodes(&fallback), blocking),
        (
            vec![
                "f2-entrance",
                "f2-lobby",
                "f2-step-west",
                "f2-step-east",
                "f2-display",
            ],
            vec!["f2-step".to_owned()]
        )
    );
}

/// Checks that a ramp next to the step lifts the block: the wheelchair route
/// to the display case takes it, 3 m + 2 s + 4 m + 1 m + 2.5 m at 1.0 m/s.
#[test]
fn find_route_takes_wheelchair_over_ramp_next_to_step() {
    let mut snapshot = test_building();
    snapshot.edges.push(Edge {
        slope_pct: 4.0,
        ..edge(
            "f2-step-ramp",
            EdgeKind::Ramp,
            "f2-step-west",
            "f2-step-east",
        )
    });
    snapshot.validate().unwrap();
    let wheelchair = profile_named(&snapshot, "wheelchair");

    let route = expect_found(route_in(
        &snapshot,
        &["f2-entrance"],
        &["f2-display"],
        &wheelchair,
    ));

    assert_eq!(
        route_edges(&route),
        [
            "f2-entrance-door",
            "f2-lobby-step",
            "f2-step-ramp",
            "f2-step-east-display",
        ]
    );
    assert_cost(route.cost_s, 12.5);
}
