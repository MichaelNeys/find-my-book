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

mod database;

use std::env::{self, VarError};
use std::net::{Ipv4Addr, SocketAddr};

use anyhow::Context;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
use sqlx::SqlitePool;
use tracing_subscriber::EnvFilter;

/// Port the server listens on when `PORT` is not set.
const DEFAULT_PORT: u16 = 8080;
/// Database used when `DATABASE_URL` is not set.
const DEFAULT_DATABASE_URL: &str = "sqlite:data/fmx.sqlite";
/// Log filter used when `RUST_LOG` is not set.
const DEFAULT_LOG_FILTER: &str = "info";
/// Cheapest query that proves the database answers.
const HEALTH_QUERY: &str = "SELECT 1";

/// Whether the server can do its work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum HealthStatus {
    /// The server and the database work.
    Ok,
    /// The server runs, but the database does not answer.
    DatabaseUnavailable,
}

/// Body of the health endpoint.
#[derive(Debug, Serialize)]
struct Health {
    /// Whether the server can do its work.
    status: HealthStatus,
    /// Version of the server.
    version: &'static str,
}

/// Reports whether the server is running and can reach the database.
///
/// # Arguments
///
/// * `pool` - The database.
///
/// # Returns
///
/// `200 OK` with status `ok`, or `503 Service Unavailable` with status
/// `database_unavailable` when the database does not answer.
async fn health(State(pool): State<SqlitePool>) -> (StatusCode, Json<Health>) {
    let (code, status) = match sqlx::query(HEALTH_QUERY).execute(&pool).await {
        Ok(_) => (StatusCode::OK, HealthStatus::Ok),
        Err(error) => {
            tracing::error!("health check cannot reach the database: {error}");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                HealthStatus::DatabaseUnavailable,
            )
        }
    };
    let body = Health {
        status,
        version: env!("CARGO_PKG_VERSION"),
    };
    (code, Json(body))
}

/// Builds the router with every endpoint of the API.
///
/// # Arguments
///
/// * `pool` - The database the handlers use.
///
/// # Returns
///
/// The router, ready to be served.
fn app(pool: SqlitePool) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .with_state(pool)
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
/// Returns an error if the variable is set but is not valid Unicode, so a
/// broken value is reported instead of silently replaced by the default.
fn optional_env(name: &str) -> anyhow::Result<Option<String>> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(VarError::NotPresent) => Ok(None),
        Err(VarError::NotUnicode(value)) => {
            anyhow::bail!("{name} is not valid Unicode: {value:?}")
        }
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

    let port = match optional_env("PORT")? {
        Some(value) => value
            .parse()
            .with_context(|| format!("invalid PORT {value:?}"))?,
        None => DEFAULT_PORT,
    };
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

    axum::serve(listener, app(pool))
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
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    use super::*;

    /// Checks that the health endpoint answers 200 when the database works.
    #[tokio::test]
    async fn health_returns_ok() {
        let pool = database::connect("sqlite::memory:").await.unwrap();
        let request = Request::get("/api/health").body(Body::empty()).unwrap();

        let response = app(pool).oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    /// Checks that the health endpoint answers 503 when the database is gone.
    #[tokio::test]
    async fn health_reports_unavailable_database() {
        let pool = database::connect("sqlite::memory:").await.unwrap();
        pool.close().await;
        let request = Request::get("/api/health").body(Body::empty()).unwrap();

        let response = app(pool).oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }
}
