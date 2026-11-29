//! Route planning: A* with route profiles, closures and directions.
//!
//! Depends only on `core`. No I/O, so the same code runs on the server and,
//! through the `wasm` crate, in the browser. Implemented in phase 2.

#![warn(missing_docs)]
#![warn(clippy::missing_docs_in_private_items)]
#![warn(clippy::missing_errors_doc)]
#![warn(clippy::missing_panics_doc)]
#![warn(clippy::unwrap_used)]
#![deny(unsafe_code)]
