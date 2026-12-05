//! What a caller asks the router for.

use core_types::{Key, Node, RouteProfile, Timestamp};

/// The question for one route search: from where, to where, for whom, when.
///
/// Closures (and the moment `at` they are checked against) are added with
/// roadmap issue #12; `at` is already part of the request.
#[derive(Debug, Clone, Copy)]
pub struct RouteRequest<'a> {
    /// The start nodes; usually one, several for a table with several access
    /// points. Each starts at cost 0.
    pub starts: &'a [Key<Node>],
    /// The goal nodes: the access points of every rack that holds the item.
    pub goals: &'a [Key<Node>],
    /// The route profile that excludes and weights edges.
    pub profile: &'a RouteProfile,
    /// The moment the route is walked, in UTC.
    pub at: Timestamp,
}
