//! Opening the SQLite database and bringing its schema up to date.
//!
//! The migrations in `crates/server/migrations/` are compiled into the binary,
//! so every start runs the ones that are still missing.

use std::path::Path;
use std::str::FromStr;

use sqlx::SqlitePool;
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

/// The migrations of the schema, embedded at compile time.
static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Errors that can occur while opening the database.
#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    /// The database URL could not be parsed.
    #[error("invalid database url {url:?}")]
    InvalidUrl {
        /// The URL as it was given.
        url: String,
        /// The parse error.
        #[source]
        source: sqlx::Error,
    },
    /// The folder for the database file could not be created.
    #[error("cannot create folder {}", path.display())]
    CreateFolder {
        /// The folder that could not be created.
        path: std::path::PathBuf,
        /// The file-system error.
        #[source]
        source: std::io::Error,
    },
    /// The database could not be opened.
    #[error("cannot open the database")]
    Connect(#[source] sqlx::Error),
    /// A migration failed.
    #[error("cannot migrate the database")]
    Migrate(#[from] MigrateError),
}

/// Opens the database at `url` and runs the migrations that are still missing.
///
/// The database file and its folder are created when they do not exist yet.
/// Every connection has foreign keys enforced and uses WAL mode.
///
/// # Arguments
///
/// * `url` - A SQLite URL such as `sqlite:data/fmx.sqlite`, or
///   `sqlite::memory:` for a database that only lives in memory.
///
/// # Returns
///
/// A connection pool on the migrated database.
///
/// # Errors
///
/// * [`DatabaseError::InvalidUrl`] if `url` is not a valid SQLite URL.
/// * [`DatabaseError::CreateFolder`] if the folder of the file cannot be created.
/// * [`DatabaseError::Connect`] if the database cannot be opened.
/// * [`DatabaseError::Migrate`] if a migration fails.
///
/// # Postconditions
///
/// * The schema contains every migration in `crates/server/migrations/`.
pub async fn connect(url: &str) -> Result<SqlitePool, DatabaseError> {
    let options = SqliteConnectOptions::from_str(url)
        .map_err(|source| DatabaseError::InvalidUrl {
            url: url.to_owned(),
            source,
        })?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal);

    create_parent_folder(options.get_filename())?;

    // An in-memory database exists once per connection, so it must have only one.
    let max_connections = if is_in_memory(url) { 1 } else { 5 };
    let pool = SqlitePoolOptions::new()
        .max_connections(max_connections)
        .connect_with(options)
        .await
        .map_err(DatabaseError::Connect)?;

    MIGRATOR.run(&pool).await?;
    Ok(pool)
}

/// Creates the folder that will hold the database file, if it is missing.
///
/// # Arguments
///
/// * `file` - The path of the database file.
///
/// # Errors
///
/// * [`DatabaseError::CreateFolder`] if the folder cannot be created.
fn create_parent_folder(file: &Path) -> Result<(), DatabaseError> {
    let Some(folder) = file
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    else {
        return Ok(());
    };
    std::fs::create_dir_all(folder).map_err(|source| DatabaseError::CreateFolder {
        path: folder.to_path_buf(),
        source,
    })
}

/// Returns whether the URL points to a database that only lives in memory.
///
/// # Arguments
///
/// * `url` - A SQLite URL.
///
/// # Returns
///
/// `true` for `sqlite::memory:` and URLs with `mode=memory`.
fn is_in_memory(url: &str) -> bool {
    url.contains(":memory:") || url.contains("mode=memory")
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A valid UTC timestamp for the tests.
    const START: &str = "2026-12-01T09:00:00Z";
    /// A valid UTC timestamp after [`START`].
    const END: &str = "2026-12-24T18:00:00Z";

    /// Opens a fresh, migrated database in memory.
    ///
    /// # Returns
    ///
    /// A pool with one connection to the new database.
    async fn memory_database() -> SqlitePool {
        connect("sqlite::memory:").await.unwrap()
    }

    /// Adds a building with levels at the given ordinals.
    ///
    /// # Arguments
    ///
    /// * `pool` - The database.
    /// * `ordinals` - The ordinal of every level to add.
    ///
    /// # Returns
    ///
    /// The ID of the first level.
    async fn insert_building(pool: &SqlitePool, ordinals: &[f64]) -> i64 {
        sqlx::query(
            "INSERT INTO building (id, tenant_id, name, timezone) \
             VALUES (1, 1, 'Library', 'Europe/Brussels')",
        )
        .execute(pool)
        .await
        .unwrap();
        let mut first_level_id = None;
        for ordinal in ordinals {
            let id = insert_level(pool, *ordinal).await.unwrap();
            first_level_id.get_or_insert(id);
        }
        first_level_id.unwrap()
    }

    /// Adds a level with the given ordinal to building 1.
    ///
    /// # Arguments
    ///
    /// * `pool` - The database.
    /// * `ordinal` - The ordinal of the new level.
    ///
    /// # Returns
    ///
    /// The ID of the new level.
    ///
    /// # Errors
    ///
    /// The error of the database when the level is rejected.
    async fn insert_level(pool: &SqlitePool, ordinal: f64) -> Result<i64, sqlx::Error> {
        let result = sqlx::query(
            "INSERT INTO level (building_id, ordinal, name, elevation_m, outline) \
             VALUES (1, ?, 'Floor', 0, '[]')",
        )
        .bind(ordinal)
        .execute(pool)
        .await?;
        Ok(result.last_insert_rowid())
    }

    /// Adds two junction nodes on a level.
    ///
    /// # Arguments
    ///
    /// * `pool` - The database.
    /// * `level_id` - The level of both nodes.
    ///
    /// # Returns
    ///
    /// The IDs of the two nodes.
    async fn insert_two_nodes(pool: &SqlitePool, level_id: i64) -> (i64, i64) {
        let mut ids = Vec::new();
        for x in [0.0, 5.0] {
            let result =
                sqlx::query("INSERT INTO node (level_id, x, y, kind) VALUES (?, ?, 0, 'junction')")
                    .bind(level_id)
                    .bind(x)
                    .execute(pool)
                    .await
                    .unwrap();
            ids.push(result.last_insert_rowid());
        }
        (ids[0], ids[1])
    }

    /// Adds an edge between two nodes.
    ///
    /// # Arguments
    ///
    /// * `pool` - The database.
    /// * `nodes` - The start and end node.
    /// * `kind` - The edge kind.
    /// * `step_count` - The number of steps.
    /// * `cost_factor` - The cost factor.
    ///
    /// # Errors
    ///
    /// The error of the database when the edge is rejected.
    async fn insert_edge(
        pool: &SqlitePool,
        nodes: (i64, i64),
        kind: &str,
        step_count: i64,
        cost_factor: f64,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "INSERT INTO edge (from_node, to_node, kind, length_m, width_m, step_count, \
             cost_factor) VALUES (?, ?, ?, 5, 1.5, ?, ?)",
        )
        .bind(nodes.0)
        .bind(nodes.1)
        .bind(kind)
        .bind(step_count)
        .bind(cost_factor)
        .execute(pool)
        .await?;
        Ok(())
    }

    /// Returns whether an error is a broken `CHECK`, `UNIQUE` or foreign key.
    ///
    /// # Arguments
    ///
    /// * `result` - The result of a query.
    ///
    /// # Returns
    ///
    /// `true` if the query failed on a constraint of the schema.
    fn is_constraint_violation<T>(result: &Result<T, sqlx::Error>) -> bool {
        match result {
            Err(sqlx::Error::Database(error)) => error.message().contains("constraint failed"),
            _ => false,
        }
    }

    /// Checks that a fresh database gets the demo tenant and its three profiles.
    #[tokio::test]
    async fn connect_inserts_reference_data() {
        let pool = memory_database().await;

        let names: Vec<String> =
            sqlx::query_scalar("SELECT name FROM route_profile WHERE tenant_id = 1 ORDER BY id")
                .fetch_all(&pool)
                .await
                .unwrap();

        assert_eq!(names, ["default", "wheelchair", "step_free"]);
    }

    /// Checks that a mezzanine at 3.5 fits between floors 3 and 4.
    #[tokio::test]
    async fn level_accepts_decimal_ordinal() {
        let pool = memory_database().await;
        insert_building(&pool, &[3.0, 4.0]).await;

        let result = insert_level(&pool, 3.5).await;

        assert!(result.is_ok());
    }

    /// Checks that a building cannot have a second floor 4.
    #[tokio::test]
    async fn level_rejects_duplicate_ordinal() {
        let pool = memory_database().await;
        insert_building(&pool, &[4.0]).await;

        let result = insert_level(&pool, 4.0).await;

        assert!(is_constraint_violation(&result));
    }

    /// Checks that two racks on one level cannot share a code.
    #[tokio::test]
    async fn rack_rejects_duplicate_code_on_level() {
        let pool = memory_database().await;
        let level_id = insert_building(&pool, &[0.0]).await;
        let insert_rack = "INSERT INTO rack (level_id, code, kind, x, y, width_m, depth_m) \
                           VALUES (?, 'K01', 'rack', 0, 0, 1, 0.3)";
        sqlx::query(insert_rack)
            .bind(level_id)
            .execute(&pool)
            .await
            .unwrap();

        let result = sqlx::query(insert_rack).bind(level_id).execute(&pool).await;

        assert!(is_constraint_violation(&result));
    }

    /// Checks that stairs without steps are rejected, so they are never step-free.
    #[tokio::test]
    async fn edge_rejects_stairs_without_steps() {
        let pool = memory_database().await;
        let level_id = insert_building(&pool, &[0.0]).await;
        let nodes = insert_two_nodes(&pool, level_id).await;

        let result = insert_edge(&pool, nodes, "stairs", 0, 1.0).await;

        assert!(is_constraint_violation(&result));
    }

    /// Checks that stairs with steps are accepted.
    #[tokio::test]
    async fn edge_accepts_stairs_with_steps() {
        let pool = memory_database().await;
        let level_id = insert_building(&pool, &[0.0]).await;
        let nodes = insert_two_nodes(&pool, level_id).await;

        let result = insert_edge(&pool, nodes, "stairs", 18, 1.0).await;

        assert!(result.is_ok());
    }

    /// Checks that a corridor cannot hide steps; they need their own step edge.
    #[tokio::test]
    async fn edge_rejects_corridor_with_steps() {
        let pool = memory_database().await;
        let level_id = insert_building(&pool, &[0.0]).await;
        let nodes = insert_two_nodes(&pool, level_id).await;

        let result = insert_edge(&pool, nodes, "corridor", 1, 1.0).await;

        assert!(is_constraint_violation(&result));
    }

    /// Checks that a cost factor below 1 is rejected, so the heuristic stays valid.
    #[tokio::test]
    async fn edge_rejects_cost_factor_below_one() {
        let pool = memory_database().await;
        let level_id = insert_building(&pool, &[0.0]).await;
        let nodes = insert_two_nodes(&pool, level_id).await;

        let result = insert_edge(&pool, nodes, "corridor", 0, 0.5).await;

        assert!(is_constraint_violation(&result));
    }

    /// Checks that foreign keys are enforced on every connection.
    #[tokio::test]
    async fn node_rejects_unknown_level() {
        let pool = memory_database().await;

        let result =
            sqlx::query("INSERT INTO node (level_id, x, y, kind) VALUES (99, 0, 0, 'junction')")
                .execute(&pool)
                .await;

        assert!(is_constraint_violation(&result));
    }

    /// Checks that a time without the UTC `Z` suffix is rejected.
    #[tokio::test]
    async fn closure_rejects_time_without_utc_suffix() {
        let pool = memory_database().await;
        let level_id = insert_building(&pool, &[0.0]).await;

        let result = sqlx::query(
            "INSERT INTO closure (level_id, reason, valid_from, valid_to) \
             VALUES (?, 'works', '2026-12-01 09:00:00', ?)",
        )
        .bind(level_id)
        .bind(END)
        .execute(&pool)
        .await;

        assert!(is_constraint_violation(&result));
    }

    /// Checks that a closure cannot end before it starts.
    #[tokio::test]
    async fn closure_rejects_end_before_start() {
        let pool = memory_database().await;
        let level_id = insert_building(&pool, &[0.0]).await;

        let result = sqlx::query(
            "INSERT INTO closure (level_id, reason, valid_from, valid_to) \
             VALUES (?, 'works', ?, ?)",
        )
        .bind(level_id)
        .bind(END)
        .bind(START)
        .execute(&pool)
        .await;

        assert!(is_constraint_violation(&result));
    }
}
