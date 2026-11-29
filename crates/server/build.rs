//! Build script of the server.

/// Tells Cargo to rebuild the server when a migration changes.
///
/// `sqlx::migrate!` embeds the files in `migrations/` at compile time, but
/// Cargo does not watch them on its own.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
