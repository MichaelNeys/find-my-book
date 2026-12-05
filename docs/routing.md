# Routing

A\* works for this, across multiple floors too, as long as the heuristic never overestimates the true cost. With a few thousand nodes even Dijkstra finishes in under a millisecond; A\* is mostly a matter of tidiness, not necessity.

The router lives in the `routing` crate and runs both on the server and in the browser (WebAssembly). It takes a graph, a profile and the active closures, and returns a node sequence with directions. Closures come with #12 and directions with #13; what the crate offers now is in the [crate interface](#crate-interface).

## Start and destination

- **Start** = one of:
  - the node behind the scanned QR code;
  - **manual entry**: the visitor picks the floor and types the code of the rack they are standing at (e.g. "Floor 2, K01"), useful when the camera does not work or a QR code is missing or damaged. The start is then that rack's access node: racks always stand back to back (or against a wall), so an ordinary rack has exactly one access point, in the aisle its code refers to.
- **Destination** = item → `placement` (the temporary one if active, otherwise the permanent one) → rack → that rack's `rack_access` nodes.

A\* searches towards all those goal nodes at once; the nearest access point wins. If an item has copies in different racks, all their access points join the same goal set.

A start or goal node that is not in the graph is skipped. The result is `Unreachable` only when none of the start nodes or none of the goal nodes is known.

Only a table or display, with one access point per free side (2–4), gives more than one start node; those are then all pushed onto the open list with cost 0 (multi-source A\*). The heuristic is unaffected, because it only depends on the goals.

```mermaid
flowchart LR
    QR[QR code K-2] --> S((start nodes))
    M[manual entry<br/>Floor 2 + K01] --> S
    I[item] --> P{placement<br/>active now?}
    P -->|temporary| T[table T1]
    P -->|permanent| R[rack K01]
    T --> A1((access 1)) & A2((access 2))
    R --> A3((access))
    S -. "A* to {goals}" .-> A1 & A2 & A3
```

## Cost function

Cost in **seconds**, not metres, so walking, stairs and elevators are comparable. $v$ is the profile's `walking_speed_m_s`, $\Delta z$ the difference in `elevation_m` between the levels of the two nodes:

| Edge | Cost |
| --- | --- |
| corridor, step, ramp | `length_m` / $v$ × `cost_factor`; a cross-level ramp too, because walking up the slope is what it costs |
| door | `length_m` / $v$ × `cost_factor`, plus a penalty by `door_type`: nothing for `open`, the profile's `door_penalty_s` for `automatic`, its `manual_door_penalty_s` for `manual` |
| stairs | `time_per_m_s` × $\Delta z$ (set per connector) |
| elevator ride | `wait_time_s` + `time_per_m_s` × $\Delta z$ (set per connector) + the profile's `elevator_penalty_s` |

`length_m` is the planar length of every edge ([data model](data-model.md#design-rules)). The cost of a stairs edge or an elevator ride is never less than its walking time: the router takes the maximum of the cost above and `length_m` / $v$ (for a ride, the sum of the `length_m` of the edges it passes). This keeps the [heuristic](#heuristic-across-floors) admissible.

`length_override_m` plays no part in the cost, also not in that walking-time minimum. `cost_factor` applies to corridors, steps, ramps and doors only, not to stairs or elevator rides; a door penalty is added after the factor, so it is not multiplied.

**Elevator rides.** The wait and the profile's penalty are paid once per ride, not on every elevator edge between stops. The router's graph therefore has one ride between each pair of stops of the same elevator, with the height difference between those two stops; it replaces the separate elevator edges in the search. The router assumes one chain of elevator edges per pair of stops: the elevator edges of a connector form a simple chain between consecutive stops, and a ride follows that chain. A ride is unusable when one of the elevator edges it passes is closed, under an active closure, excluded by the profile or one-way in the wrong direction. A route still lists the underlying edges, so directions and the map show every stop passed.

## Heuristic across floors

Because all floors share the same (x, y) origin:

$$
h(n) = \min_{g \in G} \frac{d_{xy}(n, g)}{v_{max}}
$$

- $d_{xy}$: straight-line distance in the plane;
- $v_{max}$: the walking speed of the profile;
- $G$: the set of goal nodes.

This is always an underestimate (admissible), so A\* stays optimal: every edge costs at least `length_m` / $v_{max}$, because `cost_factor >= 1`, penalties are never negative and stairs and elevators are taken as at least their walking time ([cost function](#cost-function)), and `length_m` equals $d_{xy}$ between its two nodes. For the same reason $h$ is also consistent, so a node closed by A\* never needs to be reopened.

There is no height term. An earlier version added $|z_n - z_g| \cdot c_{z,min}$, with $c_{z,min}$ the cheapest vertical cost per metre. A ramp, however, gains height for its walking time alone, which the planar term already counts, so the height term could overestimate. In a building with a ramp the only safe $c_{z,min}$ is 0, so the term adds nothing.

## Route profiles

Profiles filter and weight edges at search time, without modifying the graph. Thresholds are stored in `route_profile` per tenant.

| Profile | Excludes | Weights more heavily |
| --- | --- | --- |
| Default | closed edges | elevator (small penalty, so people who can walk take the stairs) |
| Wheelchair | stairs, steps, edges steeper than the maximum slope, edges narrower than the minimum width | manual doors |
| Step-free (walker, pushchair) | stairs, steps, edges steeper than the maximum slope | manual doors |

The thresholds are inclusive. `max_slope_pct` excludes every edge whose `slope_pct` is above the maximum, whatever its kind, not only ramps; a slope exactly at the maximum is allowed. `min_width_m` excludes every edge whose `width_m` is below the minimum; exactly the minimum is allowed. A profile without a threshold excludes nothing on that property.

Door penalties in the demo profiles (`door_penalty_s` / `manual_door_penalty_s`): default 2 / 4 s, wheelchair 2 / 15 s, step-free 2 / 8 s.

### When no accessible route exists

Compute a fallback route with the request's own profile, its exclusions ignored: the same walking speed and penalties, while closed edges and active closures still apply. The result is `Blocked`, with the edges on the fallback that the profile excludes, listed in walking order. Show them: *"No wheelchair-accessible route: stairs between floor 3 and 3.5"*. Highlight that spot on the map and offer a button to alert staff. When even the fallback finds no path, the result is `Unreachable`.

## Closures and temporary obstacles

An edge drops out if `status = closed` or if an active `closure` (within `valid_from`–`valid_to`) touches it. If an exhibition polygon intersects an edge, that edge is flagged when the closure is published. Nothing is redrawn or rebuilt. A temporary table reduces the effective width of the edges it touches (see [data model](data-model.md#racks-head-racks-and-tables)).

## From node sequence to directions

1. Merge straight segments into one step.
2. Compute the turn angle at each node: left, right, straight on.
3. Floor changes as their own step: *"Take the elevator to Floor 3"*.
4. Landmarks from node labels and QR codes: *"You pass QR point K-2"*.
5. Recompute from the new node on every scan or manual entry. It is cheap and catches wrong turns.

## Coarse navigation

Works without the graph, straight from the location hierarchy: *Building B › Floor 2 › Aisle K › Rack K01*. It is also the fallback when the graph of a floor is not finished yet.

## Validation on publish

Check per profile that every rack is reachable via at least one access point from every QR node. For a connected graph without one-way edges, a single Dijkstra from one entrance suffices; with `one_way` edges a search on the reversed graph is also needed. The editor shows unreachable racks in red.

Publish also checks the rules that span several rows and that the schema cannot enforce ([data model](data-model.md#constraints-in-the-schema)): the aisle and access points of a rack are on its level, both nodes of an edge are in one building, vertical edges connect different levels and other edges one level, a `stairs` or `elevator` edge connects two stops of one connector of the same kind, connector nodes are in their connector's building, access points are `access_point` nodes, QR codes point to nodes in their own building, and the edges of a closure are on its level. A plan that breaks one of them cannot be published.

## Crate interface

The public API of the `routing` crate (`crates/routing/src/`). The doc comments there are the detailed contracts.

```rust
impl Graph {
    pub fn from_snapshot(snapshot: &Snapshot) -> Result<Graph, GraphError>;
}

pub enum GraphError {
    UnknownNode { edge: Key<Edge>, node: Key<Node> },  // an edge points to a node not in the snapshot
    UnknownLevel { node: Key<Node>, level: Key<Level> },
    VerticalEdgeWithoutConnector { edge: Key<Edge> },   // stairs/elevator edge without a matching connector
}

pub struct RouteRequest<'a> {
    pub starts: &'a [Key<Node>],   // usually one node; several only for a table with multiple access points
    pub goals: &'a [Key<Node>],
    pub profile: &'a RouteProfile,
    pub at: Timestamp,
}

pub struct Route {
    pub nodes: Vec<Key<Node>>,     // walking order, start to goal
    pub edges: Vec<Key<Edge>>,     // edges[i] connects nodes[i] and nodes[i + 1]
    pub cost_s: f64,
}

pub enum RouteResult {
    Found(Route),
    Blocked { fallback: Route, blocking: Vec<Key<Edge>> },
    Unreachable,
}

pub fn find_route(graph: &Graph, request: &RouteRequest) -> RouteResult;
```

A `Graph` is built once per snapshot and holds every edge; profiles (and later closures) filter edges at search time, so one graph serves every request. Closures are added to `RouteRequest` by issue #12, directions by issue #13.

## Testing

The router is built and tested first on a hand-made test building (phase 2). Minimum test cases:

- a wheelchair route to 3.5 fails without an elevator stop or ramp, and succeeds with either;
- a step in a corridor blocks the wheelchair profile; a parallel ramp lifts that;
- with several access points, the nearest one wins;
- an active closure reroutes the path; after `valid_to` it no longer does;
- a temporary `placement` overrides the permanent one while it is active;
- the heuristic never overestimates: a property test (`proptest`, a dev-dependency of `routing`) checks that the A\* cost equals the Dijkstra cost on generated graphs.

A test of a single rule (a cost, a threshold, a skipped start node) builds a small graph in code. A building-wide case loads the test building or one of its [variants](development.md#test-data). The `proptest` regression files (`crates/routing/tests/*.proptest-regressions`) are committed, so a failing case found once is replayed on every run.
