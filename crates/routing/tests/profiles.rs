//! Checks that route profiles exclude edges at search time, without changing
//! the graph.
//!
//! See `docs/routing.md` ("Route profiles") and `docs/data-model.md`
//! ("Accessibility"). Most tests go from `a` at (0, 0) to `b` at (10, 0):
//! straight over the edge under test (10 m), or round over the corridors via
//! `c` at (5, 12) (13 m + 13 m). At 1 m/s that is 10 s or 26 s, so the route
//! shows whether the edge was excluded.

#![allow(clippy::unwrap_used)]

mod common;

use common::{
    assert_cost, corridor, edge, elevator, expect_blocked, expect_found, flat_snapshot, junction,
    level, open_profile, route_in, route_nodes, route_on, snapshot, stairwell, stop,
};
use core_types::{Edge, EdgeKind, RouteProfile, Snapshot};
use routing::Graph;

/// Builds a flat snapshot with a direct edge from `a` to `b` and a detour.
///
/// # Arguments
///
/// * `direct` - The edge from `a` (0, 0) to `b` (10, 0).
///
/// # Returns
///
/// The snapshot, with the corridors `a-c` and `c-b` via `c` (5, 12).
fn with_detour(direct: Edge) -> Snapshot {
    flat_snapshot(
        vec![
            junction("a", "floor", 0.0, 0.0),
            junction("b", "floor", 10.0, 0.0),
            junction("c", "floor", 5.0, 12.0),
        ],
        vec![direct, corridor("a-c", "a", "c"), corridor("c-b", "c", "b")],
    )
}

/// Builds two levels joined by stairs and, round about, by a ramp.
///
/// The stairs go from stop `a` (0, 0) on `ground` to stop `b` (10, 0) on
/// `first`, 3 m higher, at 1 s/m: max(3 s, 10 m / 1 m/s) = 10 s. The detour
/// is the ramp `a-c` to `c` (5, 12) on `first` and the corridor `c-b`, 26 s.
///
/// # Returns
///
/// The snapshot.
fn stairs_with_detour() -> Snapshot {
    snapshot(
        vec![level("ground", 0.0, 0.0), level("first", 1.0, 3.0)],
        vec![stairwell("stairs", 1.0)],
        vec![
            stop("a", "ground", 0.0, 0.0, "stairs"),
            stop("b", "first", 10.0, 0.0, "stairs"),
            junction("c", "first", 5.0, 12.0),
        ],
        vec![
            edge("a-b", EdgeKind::Stairs, "a", "b"),
            Edge {
                slope_pct: 2.0,
                ..edge("a-c", EdgeKind::Ramp, "a", "c")
            },
            corridor("c-b", "c", "b"),
        ],
    )
}

/// Checks that a profile without `allow_steps` routes round a step.
#[test]
fn find_route_excludes_step_without_allow_steps() {
    let snapshot = with_detour(edge("a-b", EdgeKind::Step, "a", "b"));
    let profile = RouteProfile {
        allow_steps: false,
        ..open_profile()
    };

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &profile));

    assert_eq!(route_nodes(&route), ["a", "c", "b"]);
}

/// Checks that a profile with `allow_steps` takes the step.
#[test]
fn find_route_uses_step_with_allow_steps() {
    let snapshot = with_detour(edge("a-b", EdgeKind::Step, "a", "b"));

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &open_profile()));

    assert_eq!(route_nodes(&route), ["a", "b"]);
}

/// Checks that a profile without `allow_stairs` takes the ramp instead of the
/// stairs: 26 s.
#[test]
fn find_route_excludes_stairs_without_allow_stairs() {
    let snapshot = stairs_with_detour();
    let profile = RouteProfile {
        allow_stairs: false,
        ..open_profile()
    };

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &profile));

    assert_cost(route.cost_s, 26.0);
}

/// Checks that a profile with `allow_stairs` takes the stairs: 10 s.
#[test]
fn find_route_uses_stairs_with_allow_stairs() {
    let snapshot = stairs_with_detour();

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &open_profile()));

    assert_cost(route.cost_s, 10.0);
}

/// Checks that a ramp steeper than `max_slope_pct` is excluded: 8% > 5%.
#[test]
fn find_route_excludes_ramp_steeper_than_max_slope() {
    let snapshot = with_detour(Edge {
        slope_pct: 8.0,
        ..edge("a-b", EdgeKind::Ramp, "a", "b")
    });
    let profile = RouteProfile {
        max_slope_pct: Some(5.0),
        ..open_profile()
    };

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &profile));

    assert_eq!(route_nodes(&route), ["a", "c", "b"]);
}

/// Checks that a ramp below `max_slope_pct` is used: 4% < 5%.
#[test]
fn find_route_uses_ramp_below_max_slope() {
    let snapshot = with_detour(Edge {
        slope_pct: 4.0,
        ..edge("a-b", EdgeKind::Ramp, "a", "b")
    });
    let profile = RouteProfile {
        max_slope_pct: Some(5.0),
        ..open_profile()
    };

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &profile));

    assert_eq!(route_nodes(&route), ["a", "b"]);
}

/// Checks that a ramp exactly at `max_slope_pct` is used: the threshold is
/// inclusive, only a steeper edge is excluded.
#[test]
fn find_route_uses_ramp_at_max_slope() {
    let snapshot = with_detour(Edge {
        slope_pct: 5.0,
        ..edge("a-b", EdgeKind::Ramp, "a", "b")
    });
    let profile = RouteProfile {
        max_slope_pct: Some(5.0),
        ..open_profile()
    };

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &profile));

    assert_eq!(route_nodes(&route), ["a", "b"]);
}

/// Checks that `max_slope_pct` applies to every edge with a slope, not only
/// to ramps: a corridor of 8% > 5% is excluded.
#[test]
fn find_route_excludes_sloped_corridor_steeper_than_max_slope() {
    let snapshot = with_detour(Edge {
        slope_pct: 8.0,
        ..corridor("a-b", "a", "b")
    });
    let profile = RouteProfile {
        max_slope_pct: Some(5.0),
        ..open_profile()
    };

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &profile));

    assert_eq!(route_nodes(&route), ["a", "c", "b"]);
}

/// Checks that a profile without a maximum slope takes any ramp.
#[test]
fn find_route_uses_steep_ramp_without_max_slope() {
    let snapshot = with_detour(Edge {
        slope_pct: 20.0,
        ..edge("a-b", EdgeKind::Ramp, "a", "b")
    });

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &open_profile()));

    assert_eq!(route_nodes(&route), ["a", "b"]);
}

/// Checks that an edge narrower than `min_width_m` is excluded:
/// 0.8 m < 0.9 m.
#[test]
fn find_route_excludes_edge_narrower_than_min_width() {
    let snapshot = with_detour(Edge {
        width_m: 0.8,
        ..corridor("a-b", "a", "b")
    });
    let profile = RouteProfile {
        min_width_m: Some(0.9),
        ..open_profile()
    };

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &profile));

    assert_eq!(route_nodes(&route), ["a", "c", "b"]);
}

/// Checks that an edge exactly as wide as `min_width_m` is used: only a
/// narrower edge is excluded.
#[test]
fn find_route_uses_edge_as_wide_as_min_width() {
    let snapshot = with_detour(Edge {
        width_m: 0.9,
        ..corridor("a-b", "a", "b")
    });
    let profile = RouteProfile {
        min_width_m: Some(0.9),
        ..open_profile()
    };

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &profile));

    assert_eq!(route_nodes(&route), ["a", "b"]);
}

/// Checks that a profile without a minimum width takes any edge.
#[test]
fn find_route_uses_narrow_edge_without_min_width() {
    let snapshot = with_detour(Edge {
        width_m: 0.5,
        ..corridor("a-b", "a", "b")
    });

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &open_profile()));

    assert_eq!(route_nodes(&route), ["a", "b"]);
}

/// Checks that an elevator ride is unusable when an elevator edge it passes
/// is excluded: the edge from `lift-1` to `lift-2` is too narrow, so the ride
/// from `lift-0` to `lift-2` is blocked by that edge.
#[test]
fn find_route_blocks_elevator_ride_over_excluded_edge() {
    let snapshot = narrow_top_elevator();
    let profile = RouteProfile {
        min_width_m: Some(0.9),
        ..open_profile()
    };

    let (fallback, blocking) =
        expect_blocked(route_in(&snapshot, &["lift-0"], &["lift-2"], &profile));

    assert_eq!(
        (route_nodes(&fallback), blocking),
        (
            vec!["lift-0", "lift-1", "lift-2"],
            vec!["lift-1-2".to_owned()]
        )
    );
}

/// Checks that the ride below the excluded elevator edge stays usable:
/// 10 s wait + 2 s/m × 4 m = 18 s.
#[test]
fn find_route_keeps_elevator_ride_below_excluded_edge() {
    let snapshot = narrow_top_elevator();
    let profile = RouteProfile {
        min_width_m: Some(0.9),
        ..open_profile()
    };

    let route = expect_found(route_in(&snapshot, &["lift-0"], &["lift-1"], &profile));

    assert_cost(route.cost_s, 18.0);
}

/// Checks that one graph serves several profiles: excluding the step for one
/// request does not remove it for the next.
#[test]
fn find_route_filters_per_request_on_one_graph() {
    let snapshot = with_detour(edge("a-b", EdgeKind::Step, "a", "b"));
    let graph = Graph::from_snapshot(&snapshot).unwrap();
    let no_steps = RouteProfile {
        allow_steps: false,
        ..open_profile()
    };
    let without_step = expect_found(route_on(&graph, &["a"], &["b"], &no_steps));

    let with_step = expect_found(route_on(&graph, &["a"], &["b"], &open_profile()));

    assert_eq!(
        (route_nodes(&without_step), route_nodes(&with_step)),
        (vec!["a", "c", "b"], vec!["a", "b"])
    );
}

/// Builds an elevator with stops at 0, 4 and 8 m whose top edge is 0.8 m wide.
///
/// It takes 2 s per metre and has a 10 s wait. The stops `lift-0`, `lift-1`
/// and `lift-2` stand at (0, 0), joined by `lift-0-1` (1.5 m wide) and
/// `lift-1-2` (0.8 m wide).
///
/// # Returns
///
/// The snapshot.
fn narrow_top_elevator() -> Snapshot {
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
            Edge {
                width_m: 0.8,
                ..edge("lift-1-2", EdgeKind::Elevator, "lift-1", "lift-2")
            },
        ],
    )
}
