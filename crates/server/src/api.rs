//! The HTTP API: every route of the server and the handlers behind them.

mod health;

use axum::Router;
use axum::routing::get;
use sqlx::SqlitePool;

/// Builds the router with every endpoint of the API.
///
/// # Arguments
///
/// * `pool` - The database the handlers use.
///
/// # Returns
///
/// The router, ready to be served.
pub fn router(pool: SqlitePool) -> Router {
    Router::new()
        .route("/api/health", get(health::health))
        .with_state(pool)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    use server::database;

    use super::*;

    /// Checks that `/api/health` is routed to the health handler.
    #[tokio::test]
    async fn router_serves_health() {
        let pool = database::connect("sqlite::memory:").await.unwrap();
        let request = Request::get("/api/health").body(Body::empty()).unwrap();

        let response = router(pool).oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }
}
