//! Domain types: building, level, rack, node, edge, route profile.
//!
//! This crate must stay free of database, network and file-system code so it
//! compiles to WebAssembly. The types are filled in during phase 1.

#![warn(missing_docs)]
#![warn(clippy::missing_docs_in_private_items)]
#![warn(clippy::missing_errors_doc)]
#![warn(clippy::missing_panics_doc)]
#![warn(clippy::unwrap_used)]
#![deny(unsafe_code)]
