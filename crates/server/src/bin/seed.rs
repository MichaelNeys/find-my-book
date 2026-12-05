//! Loads a fixture into the database, for the demo tenant.
//!
//! Usage: `seed <fixture.json>`, for example
//! `cargo run --bin seed -- fixtures/test-building.json`. It opens the
//! database at `DATABASE_URL`, runs the missing migrations and loads the
//! building of the fixture ([`server::seed::seed_file`]).

#![warn(missing_docs)]
#![warn(clippy::missing_docs_in_private_items)]
#![warn(clippy::missing_errors_doc)]
#![warn(clippy::missing_panics_doc)]
#![warn(clippy::unwrap_used)]
#![deny(unsafe_code)]

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::Context;
use tracing_subscriber::EnvFilter;

use server::{database, seed};

/// How to call the binary, shown when the arguments are wrong.
const USAGE: &str = "usage: seed <fixture.json>";
/// Log filter used when `RUST_LOG` is not set.
const DEFAULT_LOG_FILTER: &str = "info";

/// Determines the fixture to load from the command-line arguments.
///
/// # Arguments
///
/// * `args` - The arguments after the program name.
///
/// # Returns
///
/// The path in the only argument.
///
/// # Errors
///
/// Returns an error with the message [`USAGE`] if there is no argument or
/// more than one.
fn fixture_path_from(mut args: impl Iterator<Item = OsString>) -> anyhow::Result<PathBuf> {
    match (args.next(), args.next()) {
        (Some(path), None) => Ok(PathBuf::from(path)),
        _ => anyhow::bail!(USAGE),
    }
}

/// Loads the fixture named on the command line into the database.
///
/// # Errors
///
/// Returns an error if no fixture path is given, `DATABASE_URL` is set but
/// not valid, the database cannot be opened or migrated, or the fixture
/// cannot be loaded (see [`server::seed::SeedError`]); the database is then
/// unchanged.
///
/// # Postconditions
///
/// * On success, the building of the fixture is in the database and its ID
///   is logged.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let log_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_LOG_FILTER));
    tracing_subscriber::fmt().with_env_filter(log_filter).init();

    let path = fixture_path_from(env::args_os().skip(1))?;
    let database_url = database::url_from_env().context("invalid DATABASE_URL")?;

    let pool = database::connect(&database_url)
        .await
        .with_context(|| format!("cannot open database {database_url:?}"))?;
    let building_id = seed::seed_file(&pool, &path)
        .await
        .with_context(|| format!("cannot load {}", path.display()))?;
    tracing::info!(building_id, "loaded {} into {database_url}", path.display());
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Checks that exactly one argument is taken as the fixture path.
    #[test]
    fn fixture_path_from_accepts_one_path() {
        let args = [OsString::from("fixtures/test-building.json")];

        let result = fixture_path_from(args.into_iter()).unwrap();

        assert_eq!(result, PathBuf::from("fixtures/test-building.json"));
    }

    /// Checks that a call without a fixture is rejected.
    #[test]
    fn fixture_path_from_rejects_missing_path() {
        let args: [OsString; 0] = [];

        let result = fixture_path_from(args.into_iter());

        assert!(result.is_err());
    }

    /// Checks that a call with two fixtures is rejected instead of loading one.
    #[test]
    fn fixture_path_from_rejects_extra_argument() {
        let args = [OsString::from("first.json"), OsString::from("second.json")];

        let result = fixture_path_from(args.into_iter());

        assert!(result.is_err());
    }
}
