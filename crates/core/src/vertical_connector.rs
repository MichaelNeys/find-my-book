//! Stairwells, elevators and ramps between levels.

use serde::{Deserialize, Serialize};

use crate::key::Key;

/// What kind of vertical connection it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorKind {
    /// A stairwell.
    Stairs,
    /// An elevator.
    Elevator,
    /// A ramp between levels.
    Ramp,
}

/// Groups the stops of one stairwell, elevator or ramp across levels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerticalConnector {
    /// Identifies the connector.
    pub key: Key<VerticalConnector>,
    /// Stairs, elevator or ramp.
    pub kind: ConnectorKind,
    /// Name the visitor sees, such as "Main stairs".
    pub name: String,
    /// Time to climb or ride one metre of height difference, in seconds per
    /// metre; above 0, stairs and elevators only. The height difference comes
    /// from the levels' `elevation_m`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_per_m_s: Option<f64>,
    /// Average time waiting for the elevator, in seconds, paid once per ride;
    /// elevators only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_time_s: Option<f64>,
}
