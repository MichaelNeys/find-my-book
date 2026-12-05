//! Rules that decide which edges a visitor can use.

use serde::{Deserialize, Serialize};

/// Rules that exclude or weight edges for one kind of visitor.
///
/// The thresholds are data, set per organisation, never constants in code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RouteProfile {
    /// Identifies the profile: "default", "wheelchair", "step_free"; unique.
    pub name: String,
    /// Whether `step` edges may be used.
    pub allow_steps: bool,
    /// Whether `stairs` edges may be used.
    pub allow_stairs: bool,
    /// Steepest usable slope in percent; `None` for no limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_slope_pct: Option<f64>,
    /// Narrowest usable width in metres; `None` for no limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width_m: Option<f64>,
    /// Extra cost of an elevator ride, in seconds.
    #[serde(default)]
    pub elevator_penalty_s: f64,
    /// Extra cost of passing an automatic door, in seconds; at least 0.
    #[serde(default)]
    pub door_penalty_s: f64,
    /// Extra cost of passing a manual door, in seconds; at least 0.
    #[serde(default)]
    pub manual_door_penalty_s: f64,
    /// Walking speed, in m/s; gives the walking time of every edge and the
    /// search heuristic.
    pub walking_speed_m_s: f64,
}
