//! Checks the search itself: edge direction and status, several starts and
//! goals, and the three kinds of result.
//!
//! See `docs/routing.md` ("Start and destination", "Route profiles", "When
//! no accessible route exists", "Closures and temporary obstacles": an edge
//! with `status = closed` drops out) and `docs/data-model.md` (`one_way`).
//! All snapshots are flat and walked at 1 m/s, so a cost in seconds equals
//! the metres walked.

#![allow(clippy::unwrap_used)]

mod common;

use common::{
    assert_cost, corridor, door, edge, elevator, expect_blocked, expect_found, flat_snapshot,
    junction, level, open_profile, route_edges, route_in, route_nodes, snapshot, stop,
};
use core_types::{DoorType, Edge, EdgeKind, EdgeStatus, RouteProfile, Snapshot};
use routing::RouteResult;

/// Builds a flat snapshot with a direct edge from `a` to `b` and a detour.
///
/// # Arguments
///
/// * `direct` - The edge between `a` (0, 0) and `b` (10, 0).
///
/// # Returns
///
/// The snapshot, with the corridors `a-c` and `c-b` via `c` (5, 12): 26 m.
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

/// Builds a flat snapshot with only one edge, from `a` (0, 0) to `b` (10, 0).
///
/// # Arguments
///
/// * `only` - The edge between `a` and `b`.
///
/// # Returns
///
/// The snapshot.
fn single_edge(only: Edge) -> Snapshot {
    flat_snapshot(
        vec![
            junction("a", "floor", 0.0, 0.0),
            junction("b", "floor", 10.0, 0.0),
        ],
        vec![only],
    )
}

/// Returns a profile that excludes steps.
///
/// # Returns
///
/// [`open_profile`] without `allow_steps`.
fn no_steps() -> RouteProfile {
    RouteProfile {
        allow_steps: false,
        ..open_profile()
    }
}

/// Checks that a one-way edge is followed from `from_node` to `to_node`.
#[test]
fn find_route_follows_one_way_edge_forwards() {
    let snapshot = single_edge(Edge {
        one_way: true,
        ..corridor("a-b", "a", "b")
    });

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &open_profile()));

    assert_eq!(route_edges(&route), ["a-b"]);
}

/// Checks that a one-way edge is not followed backwards: from `b` to `a` the
/// route takes the 26 m detour.
#[test]
fn find_route_skips_one_way_edge_backwards() {
    let snapshot = with_detour(Edge {
        one_way: true,
        ..corridor("a-b", "a", "b")
    });

    let route = expect_found(route_in(&snapshot, &["b"], &["a"], &open_profile()));

    assert_eq!(route_nodes(&route), ["b", "c", "a"]);
}

/// Checks that a goal behind a one-way edge the wrong way round cannot be
/// reached.
#[test]
fn find_route_finds_nothing_against_only_one_way_edge() {
    let snapshot = single_edge(Edge {
        one_way: true,
        ..corridor("a-b", "a", "b")
    });

    let result = route_in(&snapshot, &["b"], &["a"], &open_profile());

    assert_eq!(result, RouteResult::Unreachable);
}

/// Checks that an ordinary edge is followed both ways.
#[test]
fn find_route_follows_two_way_edge_backwards() {
    let snapshot = single_edge(corridor("a-b", "a", "b"));

    let route = expect_found(route_in(&snapshot, &["b"], &["a"], &open_profile()));

    assert_eq!(route_nodes(&route), ["b", "a"]);
}

/// Checks that a closed edge is never used: the route takes the detour.
#[test]
fn find_route_avoids_closed_edge() {
    let snapshot = with_detour(Edge {
        status: EdgeStatus::Closed,
        ..corridor("a-b", "a", "b")
    });

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &open_profile()));

    assert_eq!(route_nodes(&route), ["a", "c", "b"]);
}

/// Checks that a goal behind a closed edge is unreachable, not blocked: a
/// closed edge is not an exclusion of the profile.
#[test]
fn find_route_finds_nothing_behind_closed_edge() {
    let snapshot = single_edge(Edge {
        status: EdgeStatus::Closed,
        ..corridor("a-b", "a", "b")
    });

    let result = route_in(&snapshot, &["a"], &["b"], &no_steps());

    assert_eq!(result, RouteResult::Unreachable);
}

/// Checks that the fallback route of a blocked result never uses a closed
/// edge: with the corridor `a-b` closed, it goes over the step `a-c`.
#[test]
fn find_route_never_uses_closed_edge_in_fallback() {
    let snapshot = flat_snapshot(
        vec![
            junction("a", "floor", 0.0, 0.0),
            junction("b", "floor", 10.0, 0.0),
            junction("c", "floor", 5.0, 12.0),
        ],
        vec![
            Edge {
                status: EdgeStatus::Closed,
                ..corridor("a-b", "a", "b")
            },
            edge("a-c", EdgeKind::Step, "a", "c"),
            corridor("c-b", "c", "b"),
        ],
    );

    let (fallback, blocking) = expect_blocked(route_in(&snapshot, &["a"], &["b"], &no_steps()));

    assert_eq!(
        (route_nodes(&fallback), blocking),
        (vec!["a", "c", "b"], vec!["a-c".to_owned()])
    );
}

/// Checks that an elevator ride over a closed elevator edge is unusable:
/// with `lift-1-2` closed, the top stop cannot be reached.
#[test]
fn find_route_skips_elevator_ride_over_closed_edge() {
    let snapshot = snapshot(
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
                status: EdgeStatus::Closed,
                ..edge("lift-1-2", EdgeKind::Elevator, "lift-1", "lift-2")
            },
        ],
    );

    let result = route_in(&snapshot, &["lift-0"], &["lift-2"], &open_profile());

    assert_eq!(result, RouteResult::Unreachable);
}

/// Checks that of several goals the one with the lowest cost wins, not the
/// one closest in a straight line: `near` at (3, 0) costs 10 m + 10.44 m by
/// way of `p`, `far` at (8, 6) costs 10 m.
#[test]
fn find_route_ends_at_cheapest_goal() {
    let snapshot = flat_snapshot(
        vec![
            junction("s", "floor", 0.0, 0.0),
            junction("p", "floor", 0.0, 10.0),
            junction("near", "floor", 3.0, 0.0),
            junction("far", "floor", 8.0, 6.0),
        ],
        vec![
            corridor("s-p", "s", "p"),
            corridor("p-near", "p", "near"),
            corridor("s-far", "s", "far"),
        ],
    );

    let route = expect_found(route_in(
        &snapshot,
        &["s"],
        &["near", "far"],
        &open_profile(),
    ));

    assert_eq!(route_nodes(&route), ["s", "far"]);
}

/// Checks that a goal that cannot be reached does not stop the search for
/// another goal that can.
#[test]
fn find_route_ignores_unreachable_goal() {
    let snapshot = flat_snapshot(
        vec![
            junction("a", "floor", 0.0, 0.0),
            junction("b", "floor", 10.0, 0.0),
            junction("island", "floor", 1.0, 0.0),
        ],
        vec![corridor("a-b", "a", "b")],
    );

    let route = expect_found(route_in(
        &snapshot,
        &["a"],
        &["island", "b"],
        &open_profile(),
    ));

    assert_eq!(route_nodes(&route), ["a", "b"]);
}

/// Checks that with several starts the route leaves from the cheapest one,
/// counted from cost 0: `s2` at (20, 0) is 6 m from the goal at (14, 0),
/// `s1` at (0, 0) is 14 m.
#[test]
fn find_route_starts_from_cheapest_start() {
    let snapshot = flat_snapshot(
        vec![
            junction("s1", "floor", 0.0, 0.0),
            junction("s2", "floor", 20.0, 0.0),
            junction("g", "floor", 14.0, 0.0),
        ],
        vec![corridor("s1-g", "s1", "g"), corridor("s2-g", "s2", "g")],
    );

    let route = expect_found(route_in(&snapshot, &["s1", "s2"], &["g"], &open_profile()));

    assert_eq!(route_nodes(&route), ["s2", "g"]);
    assert_cost(route.cost_s, 6.0);
}

/// Checks that a start that is also a goal gives a route of that one node at
/// cost 0.
#[test]
fn find_route_returns_single_node_when_start_is_goal() {
    let snapshot = single_edge(corridor("a-b", "a", "b"));

    let route = expect_found(route_in(&snapshot, &["a"], &["a", "b"], &open_profile()));

    assert_eq!(
        (route_nodes(&route), route_edges(&route), route.cost_s),
        (vec!["a"], Vec::<&str>::new(), 0.0)
    );
}

/// Checks that a route the profile excludes gives `Blocked` with the route
/// that ignores the profile and only the edges that block it: of the
/// corridor `a-c` and the step `c-b`, only the step.
#[test]
fn find_route_reports_blocking_step() {
    let snapshot = flat_snapshot(
        vec![
            junction("a", "floor", 0.0, 0.0),
            junction("c", "floor", 4.0, 0.0),
            junction("b", "floor", 5.0, 0.0),
        ],
        vec![
            corridor("a-c", "a", "c"),
            edge("c-b", EdgeKind::Step, "c", "b"),
        ],
    );

    let (fallback, blocking) = expect_blocked(route_in(&snapshot, &["a"], &["b"], &no_steps()));

    assert_eq!(
        (route_edges(&fallback), blocking),
        (vec!["a-c", "c-b"], vec!["c-b".to_owned()])
    );
}

/// Checks that every excluded edge of the fallback route is listed, in
/// walking order: first the step `a-c`, then the corridor `c-b` that is
/// narrower than the minimum width (not sorted by key).
#[test]
fn find_route_reports_every_blocking_edge() {
    let snapshot = flat_snapshot(
        vec![
            junction("a", "floor", 0.0, 0.0),
            junction("c", "floor", 1.0, 0.0),
            junction("b", "floor", 5.0, 0.0),
        ],
        vec![
            edge("step", EdgeKind::Step, "a", "c"),
            Edge {
                width_m: 0.5,
                ..corridor("narrow", "c", "b")
            },
        ],
    );
    let profile = RouteProfile {
        min_width_m: Some(0.9),
        ..no_steps()
    };

    let (_, blocking) = expect_blocked(route_in(&snapshot, &["a"], &["b"], &profile));

    assert_eq!(blocking, ["step", "narrow"]);
}

/// Checks that the blocking edges follow the walking order of the fallback
/// route, not the order of their keys: from `s` the route passes the narrow
/// `z-narrow`, the open `m-open` and the step `a-step`.
#[test]
fn find_route_lists_blocking_edges_in_walking_order() {
    let snapshot = flat_snapshot(
        vec![
            junction("s", "floor", 0.0, 0.0),
            junction("p", "floor", 2.0, 0.0),
            junction("q", "floor", 5.0, 0.0),
            junction("t", "floor", 6.0, 0.0),
        ],
        vec![
            Edge {
                width_m: 0.5,
                ..corridor("z-narrow", "s", "p")
            },
            corridor("m-open", "p", "q"),
            edge("a-step", EdgeKind::Step, "q", "t"),
        ],
    );
    let profile = RouteProfile {
        min_width_m: Some(0.9),
        ..no_steps()
    };

    let (fallback, blocking) = expect_blocked(route_in(&snapshot, &["s"], &["t"], &profile));

    assert_eq!(
        (route_edges(&fallback), blocking),
        (
            vec!["z-narrow", "m-open", "a-step"],
            vec!["z-narrow".to_owned(), "a-step".to_owned()]
        )
    );
}

/// Checks that the fallback route is chosen and costed with the request's
/// own walking speed and penalties, only its exclusions ignored.
///
/// At 2 m/s with a 20 s manual-door penalty and no steps allowed, both ways
/// from `a` to `b` contain a step. Over the manual door `a-d` and the step
/// `d-b`: 10 m / 2 m/s + 20 s = 25 s. Round over the corridor `a-c` and the
/// step `c-b`: 26 m / 2 m/s = 13 s. Without the penalty the door way would
/// win (5 s); at another speed the cost would differ.
#[test]
fn find_route_weights_fallback_with_request_profile() {
    let snapshot = flat_snapshot(
        vec![
            junction("a", "floor", 0.0, 0.0),
            junction("d", "floor", 4.0, 0.0),
            junction("b", "floor", 10.0, 0.0),
            junction("c", "floor", 5.0, 12.0),
        ],
        vec![
            door("a-d", DoorType::Manual, "a", "d"),
            edge("d-b", EdgeKind::Step, "d", "b"),
            corridor("a-c", "a", "c"),
            edge("c-b", EdgeKind::Step, "c", "b"),
        ],
    );
    let profile = RouteProfile {
        walking_speed_m_s: 2.0,
        manual_door_penalty_s: 20.0,
        ..no_steps()
    };

    let (fallback, blocking) = expect_blocked(route_in(&snapshot, &["a"], &["b"], &profile));

    assert_eq!(
        (route_nodes(&fallback), blocking),
        (vec!["a", "c", "b"], vec!["c-b".to_owned()])
    );
    assert_cost(fallback.cost_s, 13.0);
}

/// Checks that a slower route the profile allows is found rather than
/// reported as blocked: the 26 m detour, 26 s.
#[test]
fn find_route_prefers_allowed_detour_over_blocked_route() {
    let snapshot = with_detour(edge("a-b", EdgeKind::Step, "a", "b"));

    let route = expect_found(route_in(&snapshot, &["a"], &["b"], &no_steps()));

    assert_cost(route.cost_s, 26.0);
}

/// Checks that a goal in a part of the graph that no edge reaches is
/// unreachable.
#[test]
fn find_route_finds_nothing_in_disconnected_graph() {
    let snapshot = flat_snapshot(
        vec![
            junction("a", "floor", 0.0, 0.0),
            junction("b", "floor", 10.0, 0.0),
            junction("island", "floor", 1.0, 0.0),
        ],
        vec![corridor("a-b", "a", "b")],
    );

    let result = route_in(&snapshot, &["a"], &["island"], &open_profile());

    assert_eq!(result, RouteResult::Unreachable);
}

/// Checks that a start node that is not in the graph gives `Unreachable`,
/// not a panic.
#[test]
fn find_route_finds_nothing_from_unknown_start() {
    let snapshot = single_edge(corridor("a-b", "a", "b"));

    let result = route_in(&snapshot, &["nowhere"], &["b"], &open_profile());

    assert_eq!(result, RouteResult::Unreachable);
}

/// Checks that a goal node that is not in the graph gives `Unreachable`,
/// not a panic.
#[test]
fn find_route_finds_nothing_to_unknown_goal() {
    let snapshot = single_edge(corridor("a-b", "a", "b"));

    let result = route_in(&snapshot, &["a"], &["nowhere"], &open_profile());

    assert_eq!(result, RouteResult::Unreachable);
}

/// Checks that an unknown start next to a known one is skipped: the route
/// leaves from the known start `a`, 10 m.
#[test]
fn find_route_skips_unknown_start_next_to_known_one() {
    let snapshot = single_edge(corridor("a-b", "a", "b"));

    let route = expect_found(route_in(
        &snapshot,
        &["nowhere", "a"],
        &["b"],
        &open_profile(),
    ));

    assert_eq!(route_nodes(&route), ["a", "b"]);
    assert_cost(route.cost_s, 10.0);
}

/// Checks that an unknown goal next to a known one is skipped: the route
/// ends at the known goal `b`, 10 m.
#[test]
fn find_route_skips_unknown_goal_next_to_known_one() {
    let snapshot = single_edge(corridor("a-b", "a", "b"));

    let route = expect_found(route_in(
        &snapshot,
        &["a"],
        &["nowhere", "b"],
        &open_profile(),
    ));

    assert_eq!(route_nodes(&route), ["a", "b"]);
    assert_cost(route.cost_s, 10.0);
}

/// Checks that a request without start nodes gives `Unreachable`.
#[test]
fn find_route_finds_nothing_without_starts() {
    let snapshot = single_edge(corridor("a-b", "a", "b"));

    let result = route_in(&snapshot, &[], &["b"], &open_profile());

    assert_eq!(result, RouteResult::Unreachable);
}

/// Checks that a request without goal nodes gives `Unreachable`.
#[test]
fn find_route_finds_nothing_without_goals() {
    let snapshot = single_edge(corridor("a-b", "a", "b"));

    let result = route_in(&snapshot, &["a"], &[], &open_profile());

    assert_eq!(result, RouteResult::Unreachable);
}
