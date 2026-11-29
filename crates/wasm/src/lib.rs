//! Thin `wasm-bindgen` layer around `routing`, loaded by the PWA in a Web Worker.

#![warn(missing_docs)]
#![warn(clippy::missing_docs_in_private_items)]
#![warn(clippy::missing_errors_doc)]
#![warn(clippy::missing_panics_doc)]
#![warn(clippy::unwrap_used)]
#![deny(unsafe_code)]

use wasm_bindgen::prelude::*;

/// Returns the version of the routing code.
///
/// The PWA uses it to check which build of the WebAssembly package it loaded.
///
/// # Returns
///
/// The crate version, for example `0.1.0`.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}
