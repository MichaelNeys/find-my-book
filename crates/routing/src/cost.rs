//! The cost of walking an edge or taking an elevator ride, in seconds.
//!
//! See `docs/routing.md` ("Cost function") and ADR 0008. Every cost is at
//! least the walking time of the planar length, which keeps the heuristic
//! admissible.

// The search that calls these functions is the next step of issue #11.
#![expect(dead_code, reason = "called by the search, which is not written yet")]

use core_types::{DoorType, EdgeKind, RouteProfile};

use crate::graph::{Graph, GraphEdge, Ride};

/// Returns the cost of walking an edge with a route profile.
///
/// A corridor, step, ramp or door costs `length_m` / `walking_speed_m_s` ×
/// `cost_factor`, a cross-level ramp too; a door adds the profile's penalty
/// for its `door_type` after the factor. Stairs cost `time_per_m_s` × the
/// height difference between the levels of both nodes, and at least the
/// walking time. The same holds for a single elevator edge, which the search
/// only passes inside a ride.
///
/// # Arguments
///
/// * `graph` - The graph that holds the edge.
/// * `graph_edge` - The edge.
/// * `profile` - The route profile, for the walking speed and door penalties.
///
/// # Returns
///
/// The cost in seconds; the same in both directions.
///
/// # Panics
///
/// Panics if `graph_edge` is not an edge of `graph`.
///
/// # Preconditions
///
/// * `profile.walking_speed_m_s` is above 0 and its penalties are at least 0.
pub(crate) fn edge_cost_s(graph: &Graph, graph_edge: &GraphEdge, profile: &RouteProfile) -> f64 {
    let walking_s = walking_time_s(graph_edge.length_m, profile);
    match graph_edge.edge.kind {
        EdgeKind::Stairs | EdgeKind::Elevator => {
            let height_m = (graph.node(graph_edge.to).elevation_m
                - graph.node(graph_edge.from).elevation_m)
                .abs();
            // The graph only holds stairs and elevator edges whose connector
            // has a time per metre; without one, walking is all it costs.
            graph_edge.time_per_m_s.map_or(walking_s, |time_per_m_s| {
                (time_per_m_s * height_m).max(walking_s)
            })
        }
        EdgeKind::Corridor | EdgeKind::Door | EdgeKind::Step | EdgeKind::Ramp => {
            walking_s * graph_edge.edge.cost_factor + door_penalty_s(graph_edge, profile)
        }
    }
}

/// Returns the cost of an elevator ride with a route profile.
///
/// The ride costs `wait_time_s` + `time_per_m_s` × the height difference
/// between its first and last stop + the profile's `elevator_penalty_s`, and
/// at least the walking time of the summed `length_m` of the edges it
/// passes. The wait and the penalty are paid once, however many stops it
/// passes.
///
/// # Arguments
///
/// * `graph` - The graph that holds the ride.
/// * `ride` - The ride.
/// * `profile` - The route profile, for the walking speed and the penalty.
///
/// # Returns
///
/// The cost in seconds; the same in both directions.
///
/// # Panics
///
/// Panics if `ride` is not a ride of `graph`.
///
/// # Preconditions
///
/// * `profile.walking_speed_m_s` is above 0 and its penalties are at least 0.
pub(crate) fn ride_cost_s(graph: &Graph, ride: &Ride, profile: &RouteProfile) -> f64 {
    let elevation_m = |stop: Option<&usize>| stop.map_or(0.0, |&stop| graph.node(stop).elevation_m);
    let height_m = (elevation_m(ride.stops.last()) - elevation_m(ride.stops.first())).abs();
    let length_m: f64 = ride
        .edges
        .iter()
        .map(|&edge| graph.edge(edge).length_m)
        .sum();
    let ride_s = ride.wait_time_s + ride.time_per_m_s * height_m + profile.elevator_penalty_s;
    ride_s.max(walking_time_s(length_m, profile))
}

/// Returns the time to walk a planar length at the profile's walking speed.
///
/// # Arguments
///
/// * `length_m` - The length, in metres.
/// * `profile` - The route profile.
///
/// # Returns
///
/// The walking time in seconds.
///
/// # Preconditions
///
/// * `profile.walking_speed_m_s` is above 0.
pub(crate) fn walking_time_s(length_m: f64, profile: &RouteProfile) -> f64 {
    length_m / profile.walking_speed_m_s
}

/// Returns the penalty for passing an edge's door.
///
/// # Arguments
///
/// * `graph_edge` - The edge.
/// * `profile` - The route profile.
///
/// # Returns
///
/// The profile's `door_penalty_s` for an automatic door, its
/// `manual_door_penalty_s` for a manual one, and 0 s for an open door or an
/// edge without a door.
fn door_penalty_s(graph_edge: &GraphEdge, profile: &RouteProfile) -> f64 {
    match graph_edge.edge.door_type {
        Some(DoorType::Automatic) => profile.door_penalty_s,
        Some(DoorType::Manual) => profile.manual_door_penalty_s,
        Some(DoorType::Open) | None => 0.0,
    }
}
