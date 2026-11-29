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

use std::net::SocketAddr;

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

/// Body of the health endpoint.
#[derive(Debug, Serialize)]
struct Health {
    /// `ok` when the server and the database work, `database_unavailable` otherwise.
    status: &'static str,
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
    let (code, status) = match sqlx::query("SELECT 1").execute(&pool).await {
        Ok(_) => (StatusCode::OK, "ok"),
        Err(error) => {
            tracing::error!("health check cannot reach the database: {error}");
            (StatusCode::SERVICE_UNAVAILABLE, "database_unavailable")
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

/// Starts the server and runs it until Ctrl-C or SIGTERM.
///
/// # Errors
///
/// Returns an error if `PORT` is not a valid port, the database cannot be
/// opened or migrated, the port cannot be bound, or serving fails.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let log_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_LOG_FILTER));
    tracing_subscriber::fmt().with_env_filter(log_filter).init();

    let port = match std::env::var("PORT") {
        Ok(value) => value
            .parse()
            .with_context(|| format!("invalid PORT {value:?}"))?,
        Err(_) => DEFAULT_PORT,
    };
    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_owned());

    let pool = database::connect(&database_url)
        .await
        .with_context(|| format!("cannot open database {database_url:?}"))?;
    tracing::info!("database {database_url} is up to date");

    let address = SocketAddr::from(([0, 0, 0, 0], port));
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
}
