//! A* search over the walking graph.

use crate::graph::Graph;
use crate::route_request::RouteRequest;
use crate::route_result::RouteResult;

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
// Remove with the `todo!` below: the parameters are unused until then.
#[allow(unused_variables)]
pub fn find_route(graph: &Graph, request: &RouteRequest) -> RouteResult {
    todo!("implemented by the implementer agent")
}
