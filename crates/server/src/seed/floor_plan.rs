//! Seeding the floor plan: levels, walls, zones, aisles and racks.

use sqlx::SqliteConnection;

use core_types::{Aisle, Level, Rack, Snapshot, Wall, Zone};

use super::ids::Ids;
use super::{SeedError, rejected, to_json, to_text};

/// Stores the floor plan of a snapshot in a building.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `building_id` - The new building.
/// * `snapshot` - The snapshot that holds the floor plan.
/// * `ids` - The IDs of the objects stored so far.
///
/// # Errors
///
/// * [`SeedError::Unresolved`] if a key does not resolve or two objects share
///   a key, naming that object.
/// * [`SeedError::Rejected`] if the schema refuses an object, naming it.
/// * [`SeedError::Database`] if the database fails for another reason.
///
/// # Postconditions
///
/// * Every level, wall, zone, aisle and rack of `snapshot` has a row.
/// * `ids` holds the ID of every level, aisle and rack.
pub(super) async fn insert_floor_plan<'a>(
    connection: &mut SqliteConnection,
    building_id: i64,
    snapshot: &'a Snapshot,
    ids: &mut Ids<'a>,
) -> Result<(), SeedError> {
    for level in &snapshot.levels {
        let level_id = insert_level(connection, building_id, level).await?;
        ids.levels.insert(&level.key, level_id)?;
    }
    for (index, wall) in snapshot.walls.iter().enumerate() {
        insert_wall(connection, ids, index, wall).await?;
    }
    for (index, zone) in snapshot.zones.iter().enumerate() {
        insert_zone(connection, ids, index, zone).await?;
    }
    for aisle in &snapshot.aisles {
        let aisle_id = insert_aisle(connection, ids, aisle).await?;
        ids.aisles.insert(&aisle.key, aisle_id)?;
    }
    for rack in &snapshot.racks {
        let rack_id = insert_rack(connection, ids, rack).await?;
        ids.racks.insert(&rack.key, rack_id)?;
    }
    Ok(())
}

/// Stores one level.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `building_id` - The building the level belongs to.
/// * `level` - The level of the snapshot.
///
/// # Returns
///
/// The database ID of the new level.
///
/// # Errors
///
/// * [`SeedError::Rejected`] naming the level if the schema refuses it.
/// * [`SeedError::Database`] if the database fails for another reason.
async fn insert_level(
    connection: &mut SqliteConnection,
    building_id: i64,
    level: &Level,
) -> Result<i64, SeedError> {
    let ordinal = level.ordinal.value();
    let outline = to_json(&level.outline);
    sqlx::query_scalar!(
        r#"INSERT INTO level (building_id, ordinal, name, elevation_m, outline)
           VALUES (?, ?, ?, ?, ?) RETURNING id AS "id!""#,
        building_id,
        ordinal,
        level.name,
        level.elevation_m,
        outline,
    )
    .fetch_one(connection)
    .await
    .map_err(|source| rejected(format!("level {:?}", level.key), source))
}

/// Stores one wall.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `ids` - The IDs of the objects stored so far.
/// * `index` - The position of the wall in the snapshot, which names it.
/// * `wall` - The wall of the snapshot.
///
/// # Errors
///
/// * [`SeedError::Unresolved`] naming the wall as `wall <index>` if its level
///   does not resolve.
/// * [`SeedError::Rejected`] naming the wall if the schema refuses it.
/// * [`SeedError::Database`] if the database fails for another reason.
async fn insert_wall(
    connection: &mut SqliteConnection,
    ids: &Ids<'_>,
    index: usize,
    wall: &Wall,
) -> Result<(), SeedError> {
    let owner = || format!("wall {index}");
    let level_id = ids.levels.resolve(&wall.level, owner)?;
    let path = to_json(&wall.path);
    let kind = to_text(&wall.kind);
    sqlx::query!(
        "INSERT INTO wall (level_id, path, thickness_m, kind) VALUES (?, ?, ?, ?)",
        level_id,
        path,
        wall.thickness_m,
        kind,
    )
    .execute(connection)
    .await
    .map_err(|source| rejected(owner(), source))?;
    Ok(())
}

/// Stores one zone.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `ids` - The IDs of the objects stored so far.
/// * `index` - The position of the zone in the snapshot, which names it.
/// * `zone` - The zone of the snapshot.
///
/// # Errors
///
/// * [`SeedError::Unresolved`] naming the zone as `zone <index>` if its level
///   does not resolve.
/// * [`SeedError::Rejected`] naming the zone if the schema refuses it.
/// * [`SeedError::Database`] if the database fails for another reason.
async fn insert_zone(
    connection: &mut SqliteConnection,
    ids: &Ids<'_>,
    index: usize,
    zone: &Zone,
) -> Result<(), SeedError> {
    let owner = || format!("zone {index}");
    let level_id = ids.levels.resolve(&zone.level, owner)?;
    let kind = to_text(&zone.kind);
    let polygon = to_json(&zone.polygon);
    sqlx::query!(
        "INSERT INTO zone (level_id, kind, polygon, name) VALUES (?, ?, ?, ?)",
        level_id,
        kind,
        polygon,
        zone.name,
    )
    .execute(connection)
    .await
    .map_err(|source| rejected(owner(), source))?;
    Ok(())
}

/// Stores one aisle.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `ids` - The IDs of the objects stored so far.
/// * `aisle` - The aisle of the snapshot.
///
/// # Returns
///
/// The database ID of the new aisle.
///
/// # Errors
///
/// * [`SeedError::Unresolved`] naming the aisle if its level does not resolve.
/// * [`SeedError::Rejected`] naming the aisle if the schema refuses it.
/// * [`SeedError::Database`] if the database fails for another reason.
async fn insert_aisle(
    connection: &mut SqliteConnection,
    ids: &Ids<'_>,
    aisle: &Aisle,
) -> Result<i64, SeedError> {
    let owner = || format!("aisle {:?}", aisle.key);
    let level_id = ids.levels.resolve(&aisle.level, owner)?;
    sqlx::query_scalar!(
        r#"INSERT INTO aisle (level_id, code, width_m) VALUES (?, ?, ?) RETURNING id AS "id!""#,
        level_id,
        aisle.code,
        aisle.width_m,
    )
    .fetch_one(connection)
    .await
    .map_err(|source| rejected(owner(), source))
}

/// Stores one rack.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `ids` - The IDs of the objects stored so far.
/// * `rack` - The rack of the snapshot.
///
/// # Returns
///
/// The database ID of the new rack.
///
/// # Errors
///
/// * [`SeedError::Unresolved`] naming the rack if its level or aisle does not
///   resolve.
/// * [`SeedError::Rejected`] naming the rack if the schema refuses it.
/// * [`SeedError::Database`] if the database fails for another reason.
async fn insert_rack(
    connection: &mut SqliteConnection,
    ids: &Ids<'_>,
    rack: &Rack,
) -> Result<i64, SeedError> {
    let owner = || format!("rack {:?}", rack.key);
    let level_id = ids.levels.resolve(&rack.level, owner)?;
    let aisle_id = match &rack.aisle {
        Some(aisle) => Some(ids.aisles.resolve(aisle, owner)?),
        None => None,
    };
    let kind = to_text(&rack.kind);
    let valid_from = rack.valid_from.map(|at| at.to_string());
    let valid_to = rack.valid_to.map(|at| at.to_string());
    sqlx::query_scalar!(
        r#"INSERT INTO rack (level_id, aisle_id, code, kind, group_id, x, y, width_m, depth_m,
           rotation_deg, valid_from, valid_to)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id AS "id!""#,
        level_id,
        aisle_id,
        rack.code,
        kind,
        rack.group,
        rack.x,
        rack.y,
        rack.width_m,
        rack.depth_m,
        rack.rotation_deg,
        valid_from,
        valid_to,
    )
    .fetch_one(connection)
    .await
    .map_err(|source| rejected(owner(), source))
}
