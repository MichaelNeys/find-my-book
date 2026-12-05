//! Elevator rides: one between each pair of stops of the same elevator.
//!
//! The wait and the profile's elevator penalty are paid once per ride, so the
//! search walks rides instead of the separate elevator edges between
//! consecutive stops (`docs/routing.md`, "Cost function"; ADR 0008).

use std::collections::{HashMap, VecDeque};

use core_types::{ConnectorKind, EdgeKind, Key, VerticalConnector};

use super::{Arc, Graph, Via};

/// A ride between two stops of one elevator, over the elevator edges between
/// them.
#[derive(Debug, Clone)]
pub(crate) struct Ride {
    /// The stops passed, from the first to the last, both included.
    pub(crate) stops: Vec<usize>,
    /// The numbers of the elevator edges passed; `edges[i]` joins `stops[i]`
    /// and `stops[i + 1]`.
    pub(crate) edges: Vec<usize>,
    /// The elevator's `time_per_m_s`, in seconds per metre of height
    /// difference.
    pub(crate) time_per_m_s: f64,
    /// The elevator's `wait_time_s`, in seconds.
    pub(crate) wait_time_s: f64,
}

impl Graph {
    /// Adds a ride between each pair of stops of an elevator.
    ///
    /// The ride between two stops passes the elevator edges of the shortest
    /// chain of them between those stops. A ride is taken in a direction only
    /// when every edge it passes may be walked that way (`one_way`).
    ///
    /// # Arguments
    ///
    /// * `connector` - The vertical connector; anything but an elevator adds
    ///   nothing.
    ///
    /// # Postconditions
    ///
    /// * Every ride is in `self.rides`, with its arcs in `self.arcs_from`.
    pub(super) fn add_rides(&mut self, connector: &VerticalConnector) {
        if connector.kind != ConnectorKind::Elevator {
            return;
        }
        let (Some(time_per_m_s), Some(wait_time_s)) =
            (connector.time_per_m_s, connector.wait_time_s)
        else {
            return;
        };
        let links = self.elevator_links(&connector.key);
        let mut stops: Vec<usize> = links.keys().copied().collect();
        stops.sort_unstable();
        for &first in &stops {
            for (ride_stops, edges) in chains_from(first, &links) {
                // Each pair of stops gets one ride, from the lower number.
                if ride_stops.last().is_none_or(|&last| last <= first) {
                    continue;
                }
                let ride = Ride {
                    stops: ride_stops,
                    edges,
                    time_per_m_s,
                    wait_time_s,
                };
                self.add_ride(ride);
            }
        }
    }

    /// Returns the elevator edges of one elevator, by the stops they join.
    ///
    /// # Arguments
    ///
    /// * `connector` - The key of the elevator.
    ///
    /// # Returns
    ///
    /// For each stop with an elevator edge, the edges it has and the stop at
    /// their other end, in the order of the snapshot.
    fn elevator_links(
        &self,
        connector: &Key<VerticalConnector>,
    ) -> HashMap<usize, Vec<(usize, usize)>> {
        let mut links: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
        for (number, graph_edge) in self.edges.iter().enumerate() {
            if graph_edge.edge.kind != EdgeKind::Elevator
                || graph_edge.connector.as_ref() != Some(connector)
            {
                continue;
            }
            links
                .entry(graph_edge.from)
                .or_default()
                .push((number, graph_edge.to));
            links
                .entry(graph_edge.to)
                .or_default()
                .push((number, graph_edge.from));
        }
        links
    }

    /// Adds a ride and the arcs it allows.
    ///
    /// # Arguments
    ///
    /// * `ride` - The ride, with at least one edge.
    ///
    /// # Postconditions
    ///
    /// * The ride is in `self.rides`; it leaves its first stop and its last
    ///   stop for each direction every edge it passes may be walked in.
    fn add_ride(&mut self, ride: Ride) {
        let number = self.rides.len();
        let (Some(&first), Some(&last)) = (ride.stops.first(), ride.stops.last()) else {
            return;
        };
        let walkable = |reversed: bool| {
            ride.edges
                .iter()
                .zip(ride.stops.windows(2))
                .all(|(&edge, pair)| {
                    let graph_edge = &self.edges[edge];
                    let leaves = if reversed { pair[1] } else { pair[0] };
                    !graph_edge.edge.one_way || graph_edge.from == leaves
                })
        };
        let (is_forward_walkable, is_backward_walkable) = (walkable(false), walkable(true));
        if is_forward_walkable {
            self.arcs_from[first].push(Arc {
                to: last,
                via: Via::Ride {
                    ride: number,
                    is_reversed: false,
                },
            });
        }
        if is_backward_walkable {
            self.arcs_from[last].push(Arc {
                to: first,
                via: Via::Ride {
                    ride: number,
                    is_reversed: true,
                },
            });
        }
        self.rides.push(ride);
    }
}

/// Finds the shortest chain of elevator edges from one stop to every other.
///
/// # Arguments
///
/// * `first` - The stop to start from.
/// * `links` - For each stop, its elevator edges and the stop at their
///   other end.
///
/// # Returns
///
/// For each stop that the edges reach, other than `first`: the stops passed
/// from `first` to it, both included, and the edges between them in the
/// same order.
fn chains_from(
    first: usize,
    links: &HashMap<usize, Vec<(usize, usize)>>,
) -> Vec<(Vec<usize>, Vec<usize>)> {
    // Breadth-first, so each stop is reached over the fewest edges; for the
    // usual chain of consecutive stops that is the only way.
    let mut came_from: HashMap<usize, (usize, usize)> = HashMap::new();
    let mut reached = vec![first];
    let mut queue = VecDeque::from([first]);
    while let Some(stop) = queue.pop_front() {
        for &(edge, next) in links.get(&stop).map(Vec::as_slice).unwrap_or_default() {
            if next == first || came_from.contains_key(&next) {
                continue;
            }
            came_from.insert(next, (stop, edge));
            reached.push(next);
            queue.push_back(next);
        }
    }
    reached
        .into_iter()
        .skip(1)
        .map(|last| {
            let (mut stops, mut edges) = (vec![last], Vec::new());
            let mut stop = last;
            while let Some(&(previous, edge)) = came_from.get(&stop) {
                stops.push(previous);
                edges.push(edge);
                stop = previous;
            }
            stops.reverse();
            edges.reverse();
            (stops, edges)
        })
        .collect()
}
