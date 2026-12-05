# 0008. Router cost model and heuristic

- Status: accepted
- Date: 2026-12-05

## Context

Before the A\* router of phase 2 could be written, two open questions in the roadmap had to be closed.

- **Heuristic.** The heuristic had a height term $|z_n - z_g| \cdot c_{z,min}$. A cross-level ramp gains height for its walking time alone, which the planar term already counts, so the height term could overestimate and A\* would no longer always find the fastest route. Whether `length_m` of a cross-level ramp should include the height difference was also open.
- **Vertical and door costs.** `vertical_connector.level_time_s` was a time "per level", which did not say whether it counted edges or the ordinal difference (3 → 3.5), and it ignored unequal floor heights. It was not clear whether an elevator's `wait_time_s` and the profile's `elevator_penalty_s` were paid once per ride or on every elevator edge. Routing promised a door penalty, but `route_profile` had no column for it.

## Decision

1. **Heuristic without a height term:** $h(n) = \min_{g \in G} d_{xy}(n, g) / v_{max}$, with $v_{max}$ the profile's walking speed. To keep it admissible, the router takes the cost of a stairs edge or an elevator ride as at least `length_m / walking_speed_m_s`.
2. **`length_m` stays planar** for every edge, cross-level ramps included. At an 8.3% slope the 3D length is at most about 0.35% longer (the fixture ramp: 18.05 m against 18.03 m).
3. **Elevator wait once per ride.** The router's graph has one ride between each pair of stops of the same elevator, at cost `wait_time_s + time_per_m_s × |Δelevation| + elevator_penalty_s`. A ride is unusable when one of the elevator edges it passes is closed or excluded. A route still lists the underlying edges.
4. **Vertical cost from height.** `vertical_connector.time_per_m_s` (seconds per metre of height difference, from the levels' `elevation_m`) replaces `level_time_s`. Stairs cost `time_per_m_s × |Δelevation|` per edge. Only stairs and elevators have `time_per_m_s`; only elevators have `wait_time_s`. The test building uses 4.3 s/m for the stairs and 2.3 s/m for the lift (before: 15 s and 8 s per 3.5 m floor).
5. **Door penalties** in `route_profile`: `door_penalty_s` for an automatic door and `manual_door_penalty_s` for a manual one; an open door adds nothing. Demo profiles: default 2 / 4 s, wheelchair 2 / 15 s, step-free 2 / 8 s.
6. **Property test.** `routing` gets `proptest` as a dev-dependency, to check that the A\* cost equals the Dijkstra cost.

The full rules are in [routing](../routing.md#cost-function).

## Alternatives considered

| Option | Why not |
| --- | --- |
| Keep the height term with $c_{z,min} = 0$ in buildings with a ramp | Adds code and a per-building rule for a term that is 0 in every building with a cross-level ramp and gains little elsewhere |
| 3D length for cross-level ramps | A difference of at most 0.35%, for an extra exception in `Snapshot::edge_length_m` and a reseed of existing databases |
| Wait on every elevator edge | A ride that passes a stop would pay the wait (and the penalty) again for every stop, so a long ride would look too expensive and the router would take the stairs too soon |
| Time per level counted in ordinals or edges | Both are wrong for a mezzanine or for unequal floor heights; `elevation_m` already holds the real height |
| One door penalty, scaled per profile | Cannot express that only a manual door is hard in a wheelchair |

## Consequences

- A migration replaces `level_time_s` with `time_per_m_s` and adds the two door columns to `route_profile`; the snapshot types, the fixture and `seed` follow.
- The router builds the rides when it builds its graph from the snapshot; the stored graph keeps one elevator edge between consecutive stops.
- The heuristic ignores height, so on tall buildings A\* explores a little more than it would with a valid height term. With a few thousand nodes this does not matter.
