//! Seeding what hangs on the floor plan and graph: items and their placements,
//! QR codes and closures.

use sqlx::SqliteConnection;

use core_types::{Closure, Item, Placement, QrCode, Snapshot};

use super::ids::Ids;
use super::{SeedError, rejected, to_json};

/// Stores the items, placements, QR codes and closures of a snapshot.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `tenant_id` - The tenant that owns the items.
/// * `building_id` - The new building, which the QR codes hang in.
/// * `snapshot` - The snapshot that holds the content.
/// * `ids` - The IDs of the objects stored so far; holds every level, rack,
///   node and edge.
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
/// * Every item, placement, QR code and closure of `snapshot` has a row, and
///   every edge a closure lists has a `closure_edge` row.
/// * `ids` holds the ID of every item.
pub(super) async fn insert_content<'a>(
    connection: &mut SqliteConnection,
    tenant_id: i64,
    building_id: i64,
    snapshot: &'a Snapshot,
    ids: &mut Ids<'a>,
) -> Result<(), SeedError> {
    for item in &snapshot.items {
        let item_id = insert_item(connection, tenant_id, item).await?;
        ids.items.insert(&item.key, item_id)?;
    }
    for (index, placement) in snapshot.placements.iter().enumerate() {
        insert_placement(connection, ids, index, placement).await?;
    }
    for qr_code in &snapshot.qr_codes {
        insert_qr_code(connection, ids, building_id, qr_code).await?;
    }
    for closure in &snapshot.closures {
        insert_closure(connection, ids, closure).await?;
    }
    Ok(())
}

/// Stores one item.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `tenant_id` - The tenant that owns the item.
/// * `item` - The item of the snapshot.
///
/// # Returns
///
/// The database ID of the new item.
///
/// # Errors
///
/// * [`SeedError::Rejected`] naming the item if the schema refuses it.
/// * [`SeedError::Database`] if the database fails for another reason.
async fn insert_item(
    connection: &mut SqliteConnection,
    tenant_id: i64,
    item: &Item,
) -> Result<i64, SeedError> {
    let meta = to_json(&item.meta);
    sqlx::query_scalar!(
        r#"INSERT INTO item (tenant_id, type, title, external_id, meta)
           VALUES (?, ?, ?, ?, ?) RETURNING id AS "id!""#,
        tenant_id,
        item.item_type,
        item.title,
        item.external_id,
        meta,
    )
    .fetch_one(connection)
    .await
    .map_err(|source| rejected(format!("item {:?}", item.key), source))
}

/// Stores one placement.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `ids` - The IDs of the objects stored so far.
/// * `index` - The position of the placement in the snapshot, which names it.
/// * `placement` - The placement of the snapshot.
///
/// # Errors
///
/// * [`SeedError::Unresolved`] naming the placement as `placement <index>` if
///   its item or rack does not resolve.
/// * [`SeedError::Rejected`] naming the placement if the schema refuses it.
/// * [`SeedError::Database`] if the database fails for another reason.
async fn insert_placement(
    connection: &mut SqliteConnection,
    ids: &Ids<'_>,
    index: usize,
    placement: &Placement,
) -> Result<(), SeedError> {
    let owner = || format!("placement {index}");
    let item_id = ids.items.resolve(&placement.item, owner)?;
    let rack_id = ids.racks.resolve(&placement.rack, owner)?;
    let valid_from = placement.valid_from.map(|at| at.to_string());
    let valid_to = placement.valid_to.map(|at| at.to_string());
    sqlx::query!(
        "INSERT INTO placement (item_id, rack_id, copies, valid_from, valid_to) \
         VALUES (?, ?, ?, ?, ?)",
        item_id,
        rack_id,
        placement.copies,
        valid_from,
        valid_to,
    )
    .execute(connection)
    .await
    .map_err(|source| rejected(owner(), source))?;
    Ok(())
}

/// Stores one QR code.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `ids` - The IDs of the objects stored so far.
/// * `building_id` - The building the sticker hangs in.
/// * `qr_code` - The QR code of the snapshot.
///
/// # Errors
///
/// * [`SeedError::Unresolved`] naming the code as `QR code "<code>"` if its
///   node does not resolve.
/// * [`SeedError::Rejected`] naming the code if the schema refuses it.
/// * [`SeedError::Database`] if the database fails for another reason.
async fn insert_qr_code(
    connection: &mut SqliteConnection,
    ids: &Ids<'_>,
    building_id: i64,
    qr_code: &QrCode,
) -> Result<(), SeedError> {
    let owner = || format!("QR code {:?}", qr_code.code);
    let node_id = match &qr_code.node {
        Some(node) => Some(ids.nodes.resolve(node, owner)?),
        None => None,
    };
    let retired_at = qr_code.retired_at.map(|at| at.to_string());
    sqlx::query!(
        "INSERT INTO qr_code (code, building_id, node_id, retired_at) VALUES (?, ?, ?, ?)",
        qr_code.code,
        building_id,
        node_id,
        retired_at,
    )
    .execute(connection)
    .await
    .map_err(|source| rejected(owner(), source))?;
    Ok(())
}

/// Stores one closure and the edges it blocks.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `ids` - The IDs of the objects stored so far.
/// * `closure` - The closure of the snapshot.
///
/// # Errors
///
/// * [`SeedError::Unresolved`] naming the closure if its level or one of its
///   edges does not resolve.
/// * [`SeedError::Rejected`] naming the closure if the schema refuses it or
///   one of its `closure_edge` rows.
/// * [`SeedError::Database`] if the database fails for another reason.
///
/// # Postconditions
///
/// * The closure has one `closure_edge` row per edge in `closure.edges`.
async fn insert_closure(
    connection: &mut SqliteConnection,
    ids: &Ids<'_>,
    closure: &Closure,
) -> Result<(), SeedError> {
    let owner = || format!("closure {:?}", closure.key);
    let level_id = ids.levels.resolve(&closure.level, owner)?;
    let polygon = closure.polygon.as_ref().map(to_json);
    let valid_from = closure.valid_from.to_string();
    let valid_to = closure.valid_to.to_string();
    let closure_id = sqlx::query_scalar!(
        r#"INSERT INTO closure (level_id, polygon, reason, valid_from, valid_to)
           VALUES (?, ?, ?, ?, ?) RETURNING id AS "id!""#,
        level_id,
        polygon,
        closure.reason,
        valid_from,
        valid_to,
    )
    .fetch_one(&mut *connection)
    .await
    .map_err(|source| rejected(owner(), source))?;

    for edge in &closure.edges {
        let edge_id = ids.edges.resolve(edge, owner)?;
        sqlx::query!(
            "INSERT INTO closure_edge (closure_id, edge_id) VALUES (?, ?)",
            closure_id,
            edge_id,
        )
        .execute(&mut *connection)
        .await
        .map_err(|source| rejected(owner(), source))?;
    }
    Ok(())
}
