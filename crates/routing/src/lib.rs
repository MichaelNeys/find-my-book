//! Route planning: A* with route profiles, closures and directions.
//!
//! Depends only on `core`. No I/O, so the same code runs on the server and,
//! through the `wasm` crate, in the browser. A [`Graph`] is built once from a
//! snapshot; [`find_route`] then searches it for each [`RouteRequest`].

#![warn(missing_docs)]
#![warn(clippy::missing_docs_in_private_items)]
#![warn(clippy::missing_errors_doc)]
#![warn(clippy::missing_panics_doc)]
#![warn(clippy::unwrap_used)]
#![deny(unsafe_code)]

mod cost;
mod filter;
mod graph;
mod route;
mod route_request;
mod route_result;
mod search;

pub use graph::{Graph, GraphError};
pub use route::Route;
pub use route_request::RouteRequest;
pub use route_result::RouteResult;
pub use search::find_route;
