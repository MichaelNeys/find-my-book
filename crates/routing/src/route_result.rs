//! The outcome of a route search.

use core_types::{Edge, Key};

use crate::route::Route;

/// The outcome of a route search; "no accessible route" is a result, not an
/// error.
#[derive(Debug, Clone, PartialEq)]
pub enum RouteResult {
    /// The cheapest route from one of the starts to one of the goals that the
    /// profile allows.
    Found(Route),
    /// The profile allows no route, but one exists when the profile's
    /// exclusions are ignored.
    Blocked {
        /// The cheapest route with the request's own profile, its
        /// exclusions ignored: the same walking speed and penalties, so
        /// `cost_s` is what that profile would pay. Closed edges are still
        /// never used.
        fallback: Route,
        /// The edges of `fallback` that the profile excludes, in walking
        /// order, each once.
        blocking: Vec<Key<Edge>>,
    },
    /// No goal can be reached from any start, not even when the profile is
    /// ignored.
    Unreachable,
}
