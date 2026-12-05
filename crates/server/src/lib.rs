//! Library of the server: the database and loading fixtures into it.
//!
//! The binaries `server` and `seed` and the integration tests in
//! `crates/server/tests/` share these modules.

#![warn(missing_docs)]
#![warn(clippy::missing_docs_in_private_items)]
#![warn(clippy::missing_errors_doc)]
#![warn(clippy::missing_panics_doc)]
#![warn(clippy::unwrap_used)]
#![deny(unsafe_code)]

pub mod database;
pub mod seed;
