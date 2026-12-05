//! A* search over the walking graph.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use core_types::{Point, RouteProfile};

use crate::cost::{edge_cost_s, ride_cost_s, walking_time_s};
use crate::filter::{is_closed, is_excluded};
use crate::graph::{Arc, Graph, Via};
use crate::route::Route;
use crate::route_request::RouteRequest;
use crate::route_result::RouteResult;

/// Whether a search follows the route profile's exclusions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exclusions {
    /// Edges the profile excludes are not used.
    Apply,
    /// Edges the profile excludes are used, for the fallback route; closed
    /// edges are still never used.
    Ignore,
}

/// A route found by the search, with the numbers of its edges.
#[derive(Debug, Clone)]
struct FoundRoute {
    /// The route.
    route: Route,
    /// The numbers of the edges of `route`, in walking order.
    edge_numbers: Vec<usize>,
}

/// A node waiting on the open list of the search.
#[derive(Debug, Clone, Copy)]
struct OpenNode {
    /// The cost from the cheapest start plus the heuristic, in seconds.
    estimate_s: f64,
    /// The cost from the cheapest start, in seconds.
    cost_s: f64,
    /// The number of the node.
    node: usize,
}

impl PartialEq for OpenNode {
    /// Returns whether both have the same estimate.
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for OpenNode {}

impl PartialOrd for OpenNode {
    /// Orders by [`Ord`].
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OpenNode {
    /// Orders by estimate, the lowest first, so the max-heap
    /// [`BinaryHeap`] pops the most promising node.
    fn cmp(&self, other: &Self) -> Ordering {
        other.estimate_s.total_cmp(&self.estimate_s)
    }
}

/// Finds the cheapest route from the start nodes to any of the goal nodes.
///
/// Costs are in seconds, per `docs/routing.md` ("Cost function"), with the
/// walking speed and penalties of `request.profile` and the connector times
/// of the snapshot. Every start begins at cost 0 (multi-source); the search
/// ends at the goal with the lowest total cost. A `one_way` edge is only
/// followed from `from_node` to `to_node`. Edges with `status = closed` are
/// never used. The profile excludes `step` edges unless `allow_steps`,
/// `stairs` edges unless `allow_stairs`, edges of any kind whose `slope_pct`
/// is above `max_slope_pct` and edges whose `width_m` is below
/// `min_width_m`; a slope or width exactly at the threshold is allowed. An
/// elevator ride is excluded when one of the elevator edges it passes is
/// closed or excluded.
///
/// A start or goal key that is not a node of `graph` is skipped; the other
/// starts and goals are searched as usual.
///
/// # Arguments
///
/// * `graph` - The walking graph of the building.
/// * `request` - The start and goal nodes, the route profile and the moment
///   the route is walked.
///
/// # Returns
///
/// * [`RouteResult::Found`] with the cheapest route the profile allows.
/// * [`RouteResult::Blocked`] when only a route that the profile excludes
///   exists: the cheapest such route, costed with the walking speed and
///   penalties of `request.profile` and its exclusions ignored (closed edges
///   still excluded), and the edges of it that the profile excludes, in
///   walking order and each once.
/// * [`RouteResult::Unreachable`] when no known goal can be reached from a
///   known start, even with the exclusions ignored, and when none of the
///   starts or none of the goals is a node of `graph`.
///
/// # Panics
///
/// Never panics; unknown nodes give [`RouteResult::Unreachable`].
///
/// # Preconditions
///
/// * `request.profile` follows the rules of `Snapshot::validate`: a walking
///   speed above 0 m/s and penalties of at least 0 s.
///
/// # Postconditions
///
/// * `graph` is not changed.
/// * A returned route starts at one of `request.starts` and ends at one of
///   `request.goals`, both nodes of `graph`.
pub fn find_route(graph: &Graph, request: &RouteRequest) -> RouteResult {
    let starts: Vec<usize> = request
        .starts
        .iter()
        .filter_map(|key| graph.node_number(key))
        .collect();
    let goals: Vec<usize> = request
        .goals
        .iter()
        .filter_map(|key| graph.node_number(key))
        .collect();
    let profile = request.profile;
    if let Some(found) = cheapest_route(graph, &starts, &goals, profile, Exclusions::Apply) {
        return RouteResult::Found(found.route);
    }
    let Some(fallback) = cheapest_route(graph, &starts, &goals, profile, Exclusions::Ignore) else {
        return RouteResult::Unreachable;
    };
    let mut blocking = Vec::new();
    for &number in &fallback.edge_numbers {
        let edge = &graph.edge(number).edge;
        if is_excluded(edge, profile) && !blocking.contains(&edge.key) {
            blocking.push(edge.key.clone());
        }
    }
    RouteResult::Blocked {
        fallback: fallback.route,
        blocking,
    }
}

/// Finds the cheapest route, with A*.
///
/// Every start begins at cost 0. The heuristic is the planar distance to the
/// nearest goal divided by the walking speed (`docs/routing.md`, "Heuristic
/// across floors"); every arc costs at least its walking time, so it never
/// overestimates.
///
/// # Arguments
///
/// * `graph` - The walking graph.
/// * `starts` - The numbers of the start nodes.
/// * `goals` - The numbers of the goal nodes.
/// * `profile` - The route profile that weights edges, and excludes them
///   unless `exclusions` is [`Exclusions::Ignore`].
/// * `exclusions` - Whether the profile's exclusions apply.
///
/// # Returns
///
/// The cheapest route from a start to a goal that uses no closed edge, and
/// no edge the profile excludes when `exclusions` is [`Exclusions::Apply`];
/// `None` when there is none, also when `starts` or `goals` is empty.
///
/// # Panics
///
/// Panics if a number in `starts` or `goals` is not a node of `graph`.
fn cheapest_route(
    graph: &Graph,
    starts: &[usize],
    goals: &[usize],
    profile: &RouteProfile,
    exclusions: Exclusions,
) -> Option<FoundRoute> {
    let goal_positions: Vec<Point> = goals
        .iter()
        .map(|&goal| graph.node(goal).position)
        .collect();
    let heuristic_s = |node: usize| {
        let position = graph.node(node).position;
        let nearest_m = goal_positions
            .iter()
            .map(|goal| (goal.x - position.x).hypot(goal.y - position.y))
            .fold(f64::INFINITY, f64::min);
        walking_time_s(nearest_m, profile)
    };
    let mut is_goal = vec![false; graph.node_count()];
    for &goal in goals {
        is_goal[goal] = true;
    }
    let mut costs_s = vec![f64::INFINITY; graph.node_count()];
    let mut came_from: Vec<Option<(usize, Via)>> = vec![None; graph.node_count()];
    let mut open = BinaryHeap::new();
    for &start in starts {
        costs_s[start] = 0.0;
        open.push(OpenNode {
            estimate_s: heuristic_s(start),
            cost_s: 0.0,
            node: start,
        });
    }
    while let Some(OpenNode { cost_s, node, .. }) = open.pop() {
        // A node is pushed again when a cheaper way to it is found; the
        // older, dearer entry is skipped.
        if cost_s > costs_s[node] {
            continue;
        }
        if is_goal[node] {
            return Some(build_route(graph, &came_from, node, cost_s));
        }
        for arc in graph.arcs_from(node) {
            let Some(arc_cost_s) = arc_cost_s(graph, arc, profile, exclusions) else {
                continue;
            };
            let next_cost_s = cost_s + arc_cost_s;
            if next_cost_s < costs_s[arc.to] {
                costs_s[arc.to] = next_cost_s;
                came_from[arc.to] = Some((node, arc.via));
                open.push(OpenNode {
                    estimate_s: next_cost_s + heuristic_s(arc.to),
                    cost_s: next_cost_s,
                    node: arc.to,
                });
            }
        }
    }
    None
}

/// Returns the cost of an arc, if the search may take it.
///
/// An edge may be taken when it is not closed and, when the exclusions apply,
/// the profile does not exclude it; an elevator ride when that holds for
/// every edge it passes.
///
/// # Arguments
///
/// * `graph` - The walking graph that holds the arc.
/// * `arc` - The arc.
/// * `profile` - The route profile.
/// * `exclusions` - Whether the profile's exclusions apply.
///
/// # Returns
///
/// The cost in seconds, or `None` when the arc may not be taken.
///
/// # Panics
///
/// Panics if `arc` is not an arc of `graph`.
fn arc_cost_s(
    graph: &Graph,
    arc: &Arc,
    profile: &RouteProfile,
    exclusions: Exclusions,
) -> Option<f64> {
    let is_usable = |edge: usize| {
        let edge = &graph.edge(edge).edge;
        !is_closed(edge) && (exclusions == Exclusions::Ignore || !is_excluded(edge, profile))
    };
    match arc.via {
        Via::Edge(edge) => is_usable(edge).then(|| edge_cost_s(graph, graph.edge(edge), profile)),
        Via::Ride { ride, .. } => {
            let ride = graph.ride(ride);
            ride.edges
                .iter()
                .all(|&edge| is_usable(edge))
                .then(|| ride_cost_s(graph, ride, profile))
        }
    }
}

/// Builds the route that the search found to a goal.
///
/// An elevator ride is listed as the elevator edges it passes, with every
/// stop in between.
///
/// # Arguments
///
/// * `graph` - The walking graph.
/// * `came_from` - For each node reached, the node and the arc's [`Via`] it
///   was reached from; `None` for a start.
/// * `goal` - The number of the goal reached.
/// * `cost_s` - The cost of the route, in seconds.
///
/// # Returns
///
/// The route from the start the search left to `goal`, with its edge
/// numbers.
///
/// # Panics
///
/// Panics if `came_from` holds a number that is not part of `graph`.
fn build_route(
    graph: &Graph,
    came_from: &[Option<(usize, Via)>],
    goal: usize,
    cost_s: f64,
) -> FoundRoute {
    let mut steps = Vec::new();
    let mut node = goal;
    while let Some((previous, via)) = came_from[node] {
        steps.push(via);
        node = previous;
    }
    steps.reverse();
    let mut nodes = vec![graph.node(node).key.clone()];
    let mut edges = Vec::new();
    let mut edge_numbers = Vec::new();
    for via in steps {
        let passed: Vec<(usize, usize)> = match via {
            Via::Edge(edge) => {
                let graph_edge = graph.edge(edge);
                let to = if graph_edge.from == node {
                    graph_edge.to
                } else {
                    graph_edge.from
                };
                vec![(edge, to)]
            }
            Via::Ride { ride, is_reversed } => {
                let ride = graph.ride(ride);
                // Edge i joins stop i and stop i + 1: forwards it leads to
                // stop i + 1, backwards to stop i.
                let stops_reached = ride.stops.iter().copied().skip(usize::from(!is_reversed));
                let passed = ride.edges.iter().copied().zip(stops_reached);
                if is_reversed {
                    passed.rev().collect()
                } else {
                    passed.collect()
                }
            }
        };
        for (edge, to) in passed {
            edges.push(graph.edge(edge).edge.key.clone());
            edge_numbers.push(edge);
            nodes.push(graph.node(to).key.clone());
            node = to;
        }
    }
    FoundRoute {
        route: Route {
            nodes,
            edges,
            cost_s,
        },
        edge_numbers,
    }
}
