-- Router cost model of ADR 0008 (docs/adr/0008-router-cost-model.md).

-- Vertical connectors ------------------------------------------------------

-- `vertical_connector.time_per_m_s` replaces `level_time_s`: the time to climb
-- or ride one metre of height difference, in seconds per metre, with the
-- height difference taken from the levels' `elevation_m`. Stairs and
-- elevators only (a ramp costs its length divided by the walking speed).
--
-- RENAME COLUMN rewrites every reference to the column, so the CHECKs become
-- `time_per_m_s > 0` and "present exactly for stairs and elevators" without
-- rebuilding the table (a rebuild would drop the table that node.connector_id
-- references). The comment above the column in the stored CREATE TABLE is not
-- rewritten and still says "one level"; this comment is the one that holds.
--
-- Existing values were a time per level and cannot be converted exactly,
-- because floors differ in height. They are kept as they are, so a
-- development database should be reseeded: delete data/fmx.sqlite and run
-- `seed` again (docs/development.md).
ALTER TABLE vertical_connector RENAME COLUMN level_time_s TO time_per_m_s;

-- Route profiles -----------------------------------------------------------

-- Extra cost of passing an automatic door; an open door adds nothing.
ALTER TABLE route_profile
    ADD COLUMN door_penalty_s REAL NOT NULL DEFAULT 0 CHECK (door_penalty_s >= 0);

-- Extra cost of passing a manual door.
ALTER TABLE route_profile
    ADD COLUMN manual_door_penalty_s REAL NOT NULL DEFAULT 0 CHECK (manual_door_penalty_s >= 0);
