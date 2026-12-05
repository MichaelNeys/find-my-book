//! The health endpoint: whether the server runs and can reach the database.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Serialize;
use sqlx::SqlitePool;

/// Cheapest query that proves the database answers.
const HEALTH_QUERY: &str = "SELECT 1";

/// Whether the server can do its work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    /// The server and the database work.
    Ok,
    /// The server runs, but the database does not answer.
    DatabaseUnavailable,
}

/// Body of the health endpoint.
#[derive(Debug, Serialize)]
pub struct Health {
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
pub async fn health(State(pool): State<SqlitePool>) -> (StatusCode, Json<Health>) {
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use server::database;

    use super::*;

    /// Checks that a working database gives `200 OK` with status `ok`.
    #[tokio::test]
    async fn health_returns_ok() {
        let pool = database::connect("sqlite::memory:").await.unwrap();

        let (code, Json(body)) = health(State(pool)).await;

        assert_eq!((code, body.status), (StatusCode::OK, HealthStatus::Ok));
    }

    /// Checks that a closed database gives `503` with status `database_unavailable`.
    #[tokio::test]
    async fn health_reports_unavailable_database() {
        let pool = database::connect("sqlite::memory:").await.unwrap();
        pool.close().await;

        let (code, Json(body)) = health(State(pool)).await;

        assert_eq!(
            (code, body.status),
            (
                StatusCode::SERVICE_UNAVAILABLE,
                HealthStatus::DatabaseUnavailable
            )
        );
    }
}
