//! Checks that `seed_file` reads a fixture from disk and loads it, and reports
//! a file that cannot be read or is not a valid snapshot.
//!
//! See `docs/development.md` ("Test data") and `docs/architecture.md`
//! ("Snapshot format"). Every test uses a fresh in-memory database.

#![allow(clippy::unwrap_used)]

// Each test file is its own crate and uses only part of the shared helpers;
// the rest would be reported as dead code in that crate.
#[allow(dead_code)]
mod common;

use std::path::Path;

use core_types::SnapshotError;
use server::seed::{self, SeedError};

use crate::common::{TEST_BUILDING, TemporaryFile, fresh_database, temporary_path};

/// Path of the test building, relative to `crates/server`.
const TEST_BUILDING_PATH: &str = "../../fixtures/test-building.json";

/// Checks that `seed_file` loads the fixture from disk.
#[tokio::test]
async fn seed_file_loads_fixture() {
    let pool = fresh_database().await;
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(TEST_BUILDING_PATH);

    let building_id = seed::seed_file(&pool, &path).await.unwrap();

    let name: String = sqlx::query_scalar("SELECT name FROM building WHERE id = ?")
        .bind(building_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "Test library");
}

/// Checks that a file that does not exist gives `Read` with its path.
#[tokio::test]
async fn seed_file_reports_missing_file() {
    let pool = fresh_database().await;
    let path = temporary_path("missing-file");

    let result = seed::seed_file(&pool, &path).await;

    assert!(
        matches!(&result, Err(SeedError::Read { path: read_path, .. }) if *read_path == path),
        "{result:?}"
    );
}

/// Checks that a fixture with a key that does not resolve gives `Snapshot`.
#[tokio::test]
async fn seed_file_rejects_unknown_reference() {
    let pool = fresh_database().await;
    let broken = TEST_BUILDING.replacen(r#""to_node": "f2-west""#, r#""to_node": "nowhere""#, 1);
    assert_ne!(broken, TEST_BUILDING, "the fixture no longer has that edge");
    let file = TemporaryFile::new("unknown-reference", &broken);

    let result = seed::seed_file(&pool, &file.path).await;

    assert!(
        matches!(
            &result,
            Err(SeedError::Snapshot(SnapshotError::UnknownReference { key, .. })) if key == "nowhere"
        ),
        "{result:?}"
    );
}
