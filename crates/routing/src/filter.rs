//! Which edges a search may use: closed edges and the profile's exclusions.
//!
//! See `docs/routing.md` ("Route profiles", "Closures and temporary
//! obstacles"). The graph is never changed; these checks run at search time.

// The search that calls these functions is the next step of issue #11.
#![expect(dead_code, reason = "called by the search, which is not written yet")]

use core_types::{Edge, EdgeKind, EdgeStatus, RouteProfile};

/// Returns whether an edge is closed, so no search may use it.
///
/// # Arguments
///
/// * `edge` - The edge.
///
/// # Returns
///
/// `true` when its `status` is `closed`.
pub(crate) fn is_closed(edge: &Edge) -> bool {
    edge.status == EdgeStatus::Closed
}

/// Returns whether a route profile excludes an edge.
///
/// A profile excludes `step` edges unless `allow_steps`, `stairs` edges
/// unless `allow_stairs`, edges of any kind whose `slope_pct` is above
/// `max_slope_pct` and edges whose `width_m` is below `min_width_m`. The
/// thresholds are inclusive, and a profile without one excludes nothing on
/// that property. Whether the edge is closed is not part of it.
///
/// # Arguments
///
/// * `edge` - The edge.
/// * `profile` - The route profile.
///
/// # Returns
///
/// `true` when the profile excludes the edge.
pub(crate) fn is_excluded(edge: &Edge, profile: &RouteProfile) -> bool {
    let is_excluded_kind = match edge.kind {
        EdgeKind::Step => !profile.allow_steps,
        EdgeKind::Stairs => !profile.allow_stairs,
        EdgeKind::Corridor | EdgeKind::Door | EdgeKind::Ramp | EdgeKind::Elevator => false,
    };
    let is_too_steep = profile
        .max_slope_pct
        .is_some_and(|max_slope_pct| edge.slope_pct > max_slope_pct);
    let is_too_narrow = profile
        .min_width_m
        .is_some_and(|min_width_m| edge.width_m < min_width_m);
    is_excluded_kind || is_too_steep || is_too_narrow
}
