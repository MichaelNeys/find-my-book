//! Seeding the walking graph: vertical connectors, nodes, edges and the access
//! points of the racks.

use sqlx::SqliteConnection;

use core_types::{Edge, Node, RackAccess, Snapshot, VerticalConnector};

use super::ids::Ids;
use super::{SeedError, rejected, to_text};

/// Stores the walking graph of a snapshot in a building.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `building_id` - The new building.
/// * `snapshot` - The snapshot that holds the graph.
/// * `ids` - The IDs of the objects stored so far; holds every level and rack.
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
/// * Every vertical connector, node, edge and rack access of `snapshot` has a
///   row; every edge has the `length_m` of [`Snapshot::edge_length_m`].
/// * `ids` holds the ID of every vertical connector, node and edge.
pub(super) async fn insert_graph<'a>(
    connection: &mut SqliteConnection,
    building_id: i64,
    snapshot: &'a Snapshot,
    ids: &mut Ids<'a>,
) -> Result<(), SeedError> {
    for connector in &snapshot.vertical_connectors {
        let connector_id = insert_connector(connection, building_id, connector).await?;
        ids.connectors.insert(&connector.key, connector_id)?;
    }
    for node in &snapshot.nodes {
        let node_id = insert_node(connection, ids, node).await?;
        ids.nodes.insert(&node.key, node_id)?;
    }
    for edge in &snapshot.edges {
        let edge_id = insert_edge(connection, ids, snapshot, edge).await?;
        ids.edges.insert(&edge.key, edge_id)?;
    }
    for (index, access) in snapshot.rack_accesses.iter().enumerate() {
        insert_rack_access(connection, ids, index, access).await?;
    }
    Ok(())
}

/// Stores one vertical connector.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `building_id` - The building the connector belongs to.
/// * `connector` - The connector of the snapshot.
///
/// # Returns
///
/// The database ID of the new connector.
///
/// # Errors
///
/// * [`SeedError::Rejected`] naming the connector if the schema refuses it.
/// * [`SeedError::Database`] if the database fails for another reason.
async fn insert_connector(
    connection: &mut SqliteConnection,
    building_id: i64,
    connector: &VerticalConnector,
) -> Result<i64, SeedError> {
    let kind = to_text(&connector.kind);
    sqlx::query_scalar!(
        r#"INSERT INTO vertical_connector (building_id, kind, name, level_time_s, wait_time_s)
           VALUES (?, ?, ?, ?, ?) RETURNING id AS "id!""#,
        building_id,
        kind,
        connector.name,
        connector.level_time_s,
        connector.wait_time_s,
    )
    .fetch_one(connection)
    .await
    .map_err(|source| rejected(format!("vertical connector {:?}", connector.key), source))
}

/// Stores one node.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `ids` - The IDs of the objects stored so far.
/// * `node` - The node of the snapshot.
///
/// # Returns
///
/// The database ID of the new node.
///
/// # Errors
///
/// * [`SeedError::Unresolved`] naming the node if its level or connector does
///   not resolve.
/// * [`SeedError::Rejected`] naming the node if the schema refuses it.
/// * [`SeedError::Database`] if the database fails for another reason.
async fn insert_node(
    connection: &mut SqliteConnection,
    ids: &Ids<'_>,
    node: &Node,
) -> Result<i64, SeedError> {
    let owner = || format!("node {:?}", node.key);
    let level_id = ids.levels.resolve(&node.level, owner)?;
    let connector_id = match &node.connector {
        Some(connector) => Some(ids.connectors.resolve(connector, owner)?),
        None => None,
    };
    let kind = to_text(&node.kind);
    sqlx::query_scalar!(
        r#"INSERT INTO node (level_id, x, y, kind, label, connector_id)
           VALUES (?, ?, ?, ?, ?, ?) RETURNING id AS "id!""#,
        level_id,
        node.x,
        node.y,
        kind,
        node.label,
        connector_id,
    )
    .fetch_one(connection)
    .await
    .map_err(|source| rejected(owner(), source))
}

/// Stores one edge, with its length computed from its nodes.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `ids` - The IDs of the objects stored so far.
/// * `snapshot` - The snapshot that holds the nodes of the edge.
/// * `edge` - The edge of the snapshot.
///
/// # Returns
///
/// The database ID of the new edge.
///
/// # Errors
///
/// * [`SeedError::Unresolved`] naming the edge if one of its nodes does not
///   resolve.
/// * [`SeedError::Rejected`] naming the edge if the schema refuses it.
/// * [`SeedError::Database`] if the database fails for another reason.
async fn insert_edge(
    connection: &mut SqliteConnection,
    ids: &Ids<'_>,
    snapshot: &Snapshot,
    edge: &Edge,
) -> Result<i64, SeedError> {
    let owner = || format!("edge {:?}", edge.key);
    let from_node = ids.nodes.resolve(&edge.from_node, owner)?;
    let to_node = ids.nodes.resolve(&edge.to_node, owner)?;
    // Both nodes resolved, so both are in the snapshot and the length exists;
    // `None` is still reported instead of trusting that.
    let length_m = snapshot
        .edge_length_m(edge)
        .ok_or_else(|| SeedError::Unresolved {
            owner: owner(),
            reason: "has no length because a node is not in the snapshot".to_owned(),
        })?;
    let kind = to_text(&edge.kind);
    let door_type = edge.door_type.as_ref().map(to_text);
    let status = to_text(&edge.status);
    sqlx::query_scalar!(
        r#"INSERT INTO edge (from_node, to_node, kind, length_m, length_override_m, width_m,
           step_count, slope_pct, door_type, one_way, cost_factor, status)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id AS "id!""#,
        from_node,
        to_node,
        kind,
        length_m,
        edge.length_override_m,
        edge.width_m,
        edge.step_count,
        edge.slope_pct,
        door_type,
        edge.one_way,
        edge.cost_factor,
        status,
    )
    .fetch_one(connection)
    .await
    .map_err(|source| rejected(owner(), source))
}

/// Stores one access point of a rack.
///
/// # Arguments
///
/// * `connection` - The open transaction of the seed.
/// * `ids` - The IDs of the objects stored so far.
/// * `index` - The position of the access point in the snapshot, which names
///   it.
/// * `access` - The access point of the snapshot.
///
/// # Errors
///
/// * [`SeedError::Unresolved`] naming the access point as
///   `rack access <index>` if its rack or node does not resolve.
/// * [`SeedError::Rejected`] naming the access point if the schema refuses it.
/// * [`SeedError::Database`] if the database fails for another reason.
async fn insert_rack_access(
    connection: &mut SqliteConnection,
    ids: &Ids<'_>,
    index: usize,
    access: &RackAccess,
) -> Result<(), SeedError> {
    let owner = || format!("rack access {index}");
    let rack_id = ids.racks.resolve(&access.rack, owner)?;
    let node_id = ids.nodes.resolve(&access.node, owner)?;
    sqlx::query!(
        "INSERT INTO rack_access (rack_id, node_id, label) VALUES (?, ?, ?)",
        rack_id,
        node_id,
        access.label,
    )
    .execute(connection)
    .await
    .map_err(|source| rejected(owner(), source))?;
    Ok(())
}
