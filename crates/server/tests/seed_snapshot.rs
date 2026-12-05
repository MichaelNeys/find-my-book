//! Checks that `seed_snapshot` loads a building into the database: every
//! object, with its keys resolved to database IDs, for the demo tenant, in one
//! transaction that is rolled back as a whole when the schema refuses a row.
//!
//! See `docs/development.md` ("Test data", "Database and migrations"),
//! `docs/architecture.md` ("Snapshot format") and `docs/data-model.md`
//! ("Design rules", "Constraints in the schema"). Every test uses a fresh
//! in-memory database.

#![allow(clippy::unwrap_used)]

// Each test file is its own crate and uses only part of the shared helpers;
// the rest would be reported as dead code in that crate.
#[allow(dead_code)]
mod common;

use server::seed::{self, DEMO_TENANT_NAME, SeedError};

use crate::common::{
    count, count_rows, edge, edge_mut, fresh_database, test_building,
    test_building_with_second_floor_4, test_building_with_stairs_without_steps,
};

/// Tolerance for comparing lengths, in metres.
const TOLERANCE_M: f64 = 1e-9;

/// Checks that every object of the fixture becomes one row.
#[tokio::test]
async fn seed_snapshot_stores_every_object() {
    let pool = fresh_database().await;
    let snapshot = test_building();
    let closure_edges: usize = snapshot
        .closures
        .iter()
        .map(|closure| closure.edges.len())
        .sum();
    let expected = vec![
        ("tenant", 1),
        ("building", 1),
        ("level", snapshot.levels.len()),
        ("wall", snapshot.walls.len()),
        ("zone", snapshot.zones.len()),
        ("aisle", snapshot.aisles.len()),
        ("rack", snapshot.racks.len()),
        ("rack_access", snapshot.rack_accesses.len()),
        ("vertical_connector", snapshot.vertical_connectors.len()),
        ("node", snapshot.nodes.len()),
        ("edge", snapshot.edges.len()),
        ("qr_code", snapshot.qr_codes.len()),
        ("item", snapshot.items.len()),
        ("placement", snapshot.placements.len()),
        ("route_profile", snapshot.route_profiles.len()),
        ("closure", snapshot.closures.len()),
        ("closure_edge", closure_edges),
        ("plan_revision", 0),
    ];
    let expected: Vec<(&str, i64)> = expected
        .into_iter()
        .map(|(table, rows)| (table, i64::try_from(rows).unwrap()))
        .collect();

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    assert_eq!(count_rows(&pool).await, expected);
}

/// Checks that the returned ID is the building, with the fixture's name and timezone.
#[tokio::test]
async fn seed_snapshot_returns_new_building() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    let building_id = seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let building: (String, String) =
        sqlx::query_as("SELECT name, timezone FROM building WHERE id = ?")
            .bind(building_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        building,
        ("Test library".to_owned(), "Europe/Brussels".to_owned())
    );
}

/// Checks that the building keeps the fixture's plan version, without a plan revision.
#[tokio::test]
async fn seed_snapshot_keeps_plan_version_without_revision() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    let building_id = seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let plan_version: i64 = sqlx::query_scalar("SELECT plan_version FROM building WHERE id = ?")
        .bind(building_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let revisions = count(&pool, "plan_revision").await;
    assert_eq!((plan_version, revisions), (1, 0));
}

/// Checks that a database without tenants gets the demo tenant, which owns the building.
#[tokio::test]
async fn seed_snapshot_creates_demo_tenant_for_building() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    let building_id = seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let tenant_name: String = sqlx::query_scalar(
        "SELECT tenant.name FROM building JOIN tenant ON tenant.id = building.tenant_id \
         WHERE building.id = ?",
    )
    .bind(building_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(tenant_name, DEMO_TENANT_NAME);
}

/// Checks that a second building goes to the existing demo tenant, not a new one.
#[tokio::test]
async fn seed_snapshot_reuses_existing_demo_tenant() {
    let pool = fresh_database().await;
    let first = test_building();
    let mut second = test_building();
    second.building.name = "Second library".to_owned();
    // QR codes are unique across all buildings, so the copy has none.
    second.qr_codes.clear();
    seed::seed_snapshot(&pool, &first).await.unwrap();

    seed::seed_snapshot(&pool, &second).await.unwrap();

    let tenants = count(&pool, "tenant").await;
    let owners: i64 = sqlx::query_scalar("SELECT count(DISTINCT tenant_id) FROM building")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!((tenants, owners), (1, 1));
}

/// Checks that the route profiles of the fixture are created for the demo tenant.
#[tokio::test]
async fn seed_snapshot_creates_route_profiles_for_demo_tenant() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let names: Vec<String> = sqlx::query_scalar(
        "SELECT route_profile.name FROM route_profile \
         JOIN tenant ON tenant.id = route_profile.tenant_id \
         WHERE tenant.name = ? ORDER BY route_profile.name",
    )
    .bind(DEMO_TENANT_NAME)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(names, ["default", "step_free", "wheelchair"]);
}

/// Checks that a route profile keeps every value of the fixture.
#[tokio::test]
async fn seed_snapshot_stores_route_profile_values() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let wheelchair: (i64, i64, Option<f64>, Option<f64>, f64, f64, f64, f64) = sqlx::query_as(
        "SELECT allow_steps, allow_stairs, max_slope_pct, min_width_m, elevator_penalty_s, \
         door_penalty_s, manual_door_penalty_s, walking_speed_m_s FROM route_profile \
         WHERE name = 'wheelchair'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        wheelchair,
        (0, 0, Some(5.0), Some(0.9), 0.0, 2.0, 15.0, 1.0)
    );
}

/// Checks that every route profile keeps both door penalties of the fixture.
#[tokio::test]
async fn seed_snapshot_stores_door_penalties() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let penalties: Vec<(String, f64, f64)> = sqlx::query_as(
        "SELECT name, door_penalty_s, manual_door_penalty_s FROM route_profile ORDER BY name",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        penalties,
        [
            ("default".to_owned(), 2.0, 4.0),
            ("step_free".to_owned(), 2.0, 8.0),
            ("wheelchair".to_owned(), 2.0, 15.0)
        ]
    );
}

/// Checks that every vertical connector keeps its time per metre and waiting
/// time: 4.3 s/m for the stairs, 2.3 s/m and a 20 s wait for the lift, none
/// for the ramp.
#[tokio::test]
async fn seed_snapshot_stores_connector_times() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let times: Vec<(String, Option<f64>, Option<f64>)> = sqlx::query_as(
        "SELECT name, time_per_m_s, wait_time_s FROM vertical_connector ORDER BY name",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        times,
        [
            ("Lift".to_owned(), Some(2.3), Some(20.0)),
            ("Main stairs".to_owned(), Some(4.3), None),
            ("Mezzanine ramp".to_owned(), None, None)
        ]
    );
}

/// Checks that a profile the tenant already has is kept, not duplicated or overwritten.
#[tokio::test]
async fn seed_snapshot_keeps_existing_route_profile() {
    let pool = fresh_database().await;
    let tenant_id = sqlx::query("INSERT INTO tenant (name) VALUES (?)")
        .bind(DEMO_TENANT_NAME)
        .execute(&pool)
        .await
        .unwrap()
        .last_insert_rowid();
    sqlx::query(
        "INSERT INTO route_profile (tenant_id, name, allow_steps, allow_stairs, \
         elevator_penalty_s, walking_speed_m_s) VALUES (?, 'wheelchair', 0, 0, 10, 0.8)",
    )
    .bind(tenant_id)
    .execute(&pool)
    .await
    .unwrap();
    let snapshot = test_building();

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let wheelchairs: Vec<(f64, f64)> = sqlx::query_as(
        "SELECT elevator_penalty_s, walking_speed_m_s FROM route_profile \
         WHERE name = 'wheelchair'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(wheelchairs, [(10.0, 0.8)]);
}

/// Checks that a placement points to the rack its key named: Dune is on K01 of floor 3.
#[tokio::test]
async fn seed_snapshot_resolves_placement_to_rack() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let racks: Vec<(String, f64)> = sqlx::query_as(
        "SELECT rack.code, level.ordinal FROM placement \
         JOIN item ON item.id = placement.item_id \
         JOIN rack ON rack.id = placement.rack_id \
         JOIN level ON level.id = rack.level_id \
         WHERE item.title = 'Dune'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(racks, [("K01".to_owned(), 3.0)]);
}

/// Checks that the access points of the table are its north and south nodes.
#[tokio::test]
async fn seed_snapshot_resolves_rack_access_to_node() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let access_points: Vec<(String, f64, f64)> = sqlx::query_as(
        "SELECT rack_access.label, node.x, node.y FROM rack_access \
         JOIN rack ON rack.id = rack_access.rack_id \
         JOIN node ON node.id = rack_access.node_id \
         WHERE rack.code = 'T01' ORDER BY rack_access.label",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        access_points,
        [
            ("north".to_owned(), 12.0, 6.0),
            ("south".to_owned(), 12.0, 4.0)
        ]
    );
}

/// Checks that an edge connects the nodes its keys named, in the same direction:
/// the ramp runs from (2, 8) on floor 3 to (20, 9) on the mezzanine.
#[tokio::test]
async fn seed_snapshot_resolves_edge_nodes() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let ramps: Vec<(f64, f64, f64, f64, f64, f64)> = sqlx::query_as(
        "SELECT from_level.ordinal, from_node.x, from_node.y, \
         to_level.ordinal, to_node.x, to_node.y FROM edge \
         JOIN node AS from_node ON from_node.id = edge.from_node \
         JOIN level AS from_level ON from_level.id = from_node.level_id \
         JOIN node AS to_node ON to_node.id = edge.to_node \
         JOIN level AS to_level ON to_level.id = to_node.level_id \
         WHERE edge.kind = 'ramp'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(ramps, [(3.0, 2.0, 8.0, 3.5, 20.0, 9.0)]);
}

/// Checks that a closure blocks the edge its key named: the corridor from
/// (8, 3) to (22, 3) on floor 4.
#[tokio::test]
async fn seed_snapshot_resolves_closure_edge() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let blocked: Vec<(String, f64, f64, f64, f64, f64)> = sqlx::query_as(
        "SELECT closure.reason, level.ordinal, from_node.x, from_node.y, to_node.x, to_node.y \
         FROM closure_edge \
         JOIN closure ON closure.id = closure_edge.closure_id \
         JOIN edge ON edge.id = closure_edge.edge_id \
         JOIN node AS from_node ON from_node.id = edge.from_node \
         JOIN level ON level.id = from_node.level_id \
         JOIN node AS to_node ON to_node.id = edge.to_node",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        blocked,
        [("Works on floor 4".to_owned(), 4.0, 8.0, 3.0, 22.0, 3.0)]
    );
}

/// Checks that `length_m` is computed from the coordinates of the two nodes.
#[tokio::test]
async fn seed_snapshot_computes_edge_length() {
    let pool = fresh_database().await;
    let snapshot = test_building();
    // The corridor from (12, 4) to (10.5, 5) on floor 2 runs diagonally.
    let corridor = edge(&snapshot, "f2-table-around-1");

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let length_m: f64 = sqlx::query_scalar(
        "SELECT edge.length_m FROM edge \
         JOIN node AS from_node ON from_node.id = edge.from_node \
         JOIN node AS to_node ON to_node.id = edge.to_node \
         JOIN level ON level.id = from_node.level_id \
         WHERE level.ordinal = 2 AND from_node.x = 12 AND from_node.y = 4 \
         AND to_node.x = 10.5 AND to_node.y = 5",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let expected_m = snapshot.edge_length_m(corridor).unwrap();
    assert!((length_m - expected_m).abs() < TOLERANCE_M, "{length_m}");
}

/// Checks that the `length_override_m` of an elevator edge is stored.
#[tokio::test]
async fn seed_snapshot_stores_length_override() {
    let pool = fresh_database().await;
    let mut snapshot = test_building();
    edge_mut(&mut snapshot, "lift-2-3").length_override_m = Some(6.5);

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let overrides: Vec<Option<f64>> = sqlx::query_scalar(
        "SELECT edge.length_override_m FROM edge \
         JOIN node AS from_node ON from_node.id = edge.from_node \
         JOIN level ON level.id = from_node.level_id \
         WHERE edge.kind = 'elevator' AND level.ordinal = 2",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(overrides, [Some(6.5)]);
}

/// Checks that a retired QR code is stored with its time and without a node,
/// in the new building.
#[tokio::test]
async fn seed_snapshot_stores_retired_qr_code() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    let building_id = seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let qr_code: (i64, Option<i64>, Option<String>) = sqlx::query_as(
        "SELECT building_id, node_id, retired_at FROM qr_code WHERE code = 'qr-0e44'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        qr_code,
        (building_id, None, Some("2026-10-01T08:00:00Z".to_owned()))
    );
}

/// Checks that a QR code points to the node its key named: the main entrance.
#[tokio::test]
async fn seed_snapshot_resolves_qr_code_to_node() {
    let pool = fresh_database().await;
    let snapshot = test_building();

    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let node: (Option<String>, f64, f64) = sqlx::query_as(
        "SELECT node.label, node.x, node.y FROM qr_code \
         JOIN node ON node.id = qr_code.node_id WHERE qr_code.code = 'qr-7f3a'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(node, (Some("Main entrance".to_owned()), 12.0, 0.0));
}

/// Checks that seeding a building the demo tenant already has is refused,
/// naming the building.
#[tokio::test]
async fn seed_snapshot_refuses_existing_building() {
    let pool = fresh_database().await;
    let snapshot = test_building();
    seed::seed_snapshot(&pool, &snapshot).await.unwrap();

    let result = seed::seed_snapshot(&pool, &snapshot).await;

    assert!(
        matches!(&result, Err(SeedError::BuildingExists { name }) if name == "Test library"),
        "{result:?}"
    );
}

/// Checks that a refused second run leaves every table as it was.
#[tokio::test]
async fn seed_snapshot_keeps_database_when_building_exists() {
    let pool = fresh_database().await;
    let snapshot = test_building();
    seed::seed_snapshot(&pool, &snapshot).await.unwrap();
    let before = count_rows(&pool).await;

    let _refused = seed::seed_snapshot(&pool, &snapshot).await;

    assert_eq!(count_rows(&pool).await, before);
}

/// Checks that the schema refuses a second floor 4, naming that level.
#[tokio::test]
async fn seed_snapshot_rejects_duplicate_ordinal() {
    let pool = fresh_database().await;
    let snapshot = test_building_with_second_floor_4();

    let result = seed::seed_snapshot(&pool, &snapshot).await;

    assert!(
        matches!(
            &result,
            Err(SeedError::Rejected { owner, source: sqlx::Error::Database(_) })
                if owner == r#"level "floor-4-copy""#
        ),
        "{result:?}"
    );
}

/// Checks that a refused level rolls back everything, the demo tenant included.
#[tokio::test]
async fn seed_snapshot_rolls_back_rejected_level() {
    let pool = fresh_database().await;
    let snapshot = test_building_with_second_floor_4();

    let _rejected = seed::seed_snapshot(&pool, &snapshot).await;

    let rows = (
        count(&pool, "tenant").await,
        count(&pool, "building").await,
        count(&pool, "level").await,
    );
    assert_eq!(rows, (0, 0, 0));
}

/// Checks that the schema refuses stairs without steps, naming that edge.
#[tokio::test]
async fn seed_snapshot_rejects_stairs_without_steps() {
    let pool = fresh_database().await;
    let snapshot = test_building_with_stairs_without_steps();

    let result = seed::seed_snapshot(&pool, &snapshot).await;

    assert!(
        matches!(
            &result,
            Err(SeedError::Rejected { owner, source: sqlx::Error::Database(_) })
                if owner == r#"edge "stairs-2-3""#
        ),
        "{result:?}"
    );
}

/// Checks that a refused edge rolls back every row written before it.
#[tokio::test]
async fn seed_snapshot_rolls_back_rejected_edge() {
    let pool = fresh_database().await;
    let snapshot = test_building_with_stairs_without_steps();

    let _rejected = seed::seed_snapshot(&pool, &snapshot).await;

    let rows = count_rows(&pool).await;
    assert!(rows.iter().all(|(_, rows)| *rows == 0), "{rows:?}");
}
