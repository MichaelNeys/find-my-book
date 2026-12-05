//! HTTP API of Find My X: buildings, search, routes and snapshots.
//!
//! On start the server opens the database at `DATABASE_URL`, runs the missing
//! migrations and listens on `PORT`.

#![warn(missing_docs)]
#![warn(clippy::missing_docs_in_private_items)]
#![warn(clippy::missing_errors_doc)]
#![warn(clippy::missing_panics_doc)]
#![warn(clippy::unwrap_used)]
#![deny(unsafe_code)]

mod api;

use std::env::{self, VarError};
use std::net::{Ipv4Addr, SocketAddr};

use anyhow::Context;
use tracing_subscriber::EnvFilter;

use server::database;

/// Port the server listens on when `PORT` is not set.
const DEFAULT_PORT: u16 = 8080;
/// Database used when `DATABASE_URL` is not set.
const DEFAULT_DATABASE_URL: &str = "sqlite:data/fmx.sqlite";
/// Log filter used when `RUST_LOG` is not set.
const DEFAULT_LOG_FILTER: &str = "info";

/// Turns the result of reading an environment variable into an optional value.
///
/// # Arguments
///
/// * `name` - The name of the variable, for the error message.
/// * `value` - What [`env::var`] returned for it.
///
/// # Returns
///
/// The value, or `None` when the variable is not set.
///
/// # Errors
///
/// Returns an error if the variable is set but is not valid Unicode, so a
/// broken value is reported instead of silently replaced by the default.
fn optional_value(name: &str, value: Result<String, VarError>) -> anyhow::Result<Option<String>> {
    match value {
        Ok(value) => Ok(Some(value)),
        Err(VarError::NotPresent) => Ok(None),
        Err(VarError::NotUnicode(value)) => {
            anyhow::bail!("{name} is not valid Unicode: {value:?}")
        }
    }
}

/// Reads an environment variable that may be missing.
///
/// # Arguments
///
/// * `name` - The name of the variable.
///
/// # Returns
///
/// The value, or `None` when the variable is not set.
///
/// # Errors
///
/// Returns an error if the variable is set but is not valid Unicode.
fn optional_env(name: &str) -> anyhow::Result<Option<String>> {
    optional_value(name, env::var(name))
}

/// Determines the port to listen on from the value of `PORT`.
///
/// # Arguments
///
/// * `value` - The value of `PORT`, or `None` when it is not set.
///
/// # Returns
///
/// The port in `value`, or [`DEFAULT_PORT`] when it is not set.
///
/// # Errors
///
/// Returns an error if `value` is not a number from 0 to 65535.
fn port_from(value: Option<String>) -> anyhow::Result<u16> {
    match value {
        Some(value) => value
            .parse()
            .with_context(|| format!("invalid PORT {value:?}")),
        None => Ok(DEFAULT_PORT),
    }
}

/// Starts the server and runs it until Ctrl-C or SIGTERM.
///
/// # Errors
///
/// Returns an error if `PORT` or `DATABASE_URL` is set but not valid, the
/// database cannot be opened or migrated, the port cannot be bound, or
/// serving fails.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let log_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_LOG_FILTER));
    tracing_subscriber::fmt().with_env_filter(log_filter).init();

    let port = port_from(optional_env("PORT")?)?;
    let database_url =
        optional_env("DATABASE_URL")?.unwrap_or_else(|| DEFAULT_DATABASE_URL.to_owned());

    let pool = database::connect(&database_url)
        .await
        .with_context(|| format!("cannot open database {database_url:?}"))?;
    tracing::info!("database {database_url} is up to date");

    let address = SocketAddr::from((Ipv4Addr::UNSPECIFIED, port));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .with_context(|| format!("cannot listen on {address}"))?;
    tracing::info!("listening on http://{address}");

    axum::serve(listener, api::router(pool))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;
    Ok(())
}

/// Waits until the server should stop: Ctrl-C or SIGTERM.
///
/// SIGTERM is what `docker compose stop` sends. When a signal handler cannot
/// be installed, that signal is logged and ignored, and the other one still
/// stops the server.
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!("cannot listen for Ctrl-C: {error}");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!("cannot listen for SIGTERM: {error}");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Checks that a missing variable gives `None` instead of an error.
    #[test]
    fn optional_value_accepts_missing_variable() {
        let value = Err(VarError::NotPresent);

        let result = optional_value("PORT", value).unwrap();

        assert_eq!(result, None);
    }

    /// Checks that a value that is not valid Unicode is reported, not replaced.
    #[cfg(unix)]
    #[test]
    fn optional_value_rejects_non_unicode_value() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let value = Err(VarError::NotUnicode(OsString::from_vec(vec![0xff])));

        let result = optional_value("PORT", value);

        assert!(result.is_err());
    }

    /// Checks that the default port is used when `PORT` is not set.
    #[test]
    fn port_from_uses_default_when_missing() {
        let result = port_from(None).unwrap();

        assert_eq!(result, DEFAULT_PORT);
    }

    /// Checks that a valid `PORT` is used.
    #[test]
    fn port_from_accepts_valid_port() {
        let result = port_from(Some("9090".to_owned())).unwrap();

        assert_eq!(result, 9090);
    }

    /// Checks that a `PORT` that is not a port number is rejected.
    #[test]
    fn port_from_rejects_invalid_port() {
        let result = port_from(Some("eighty".to_owned()));

        assert!(result.is_err());
    }
}
