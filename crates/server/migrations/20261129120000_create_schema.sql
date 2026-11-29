-- Initial schema: every table from docs/data-model.md.
--
-- Conventions used throughout:
-- * Every table is STRICT, so SQLite rejects values of the wrong type.
-- * Booleans are INTEGER 0/1, checked with IN (0, 1).
-- * Points in time are UTC text in ISO 8601 (2026-11-29T14:00:00Z), checked
--   with GLOB, so they compare and sort correctly as text.
-- * JSON columns are TEXT, checked with json_valid().
-- * Enum columns are TEXT limited to their snake_case values.
-- * Lengths are in metres, times in seconds, angles in degrees, slopes in %.

-- Organisation -------------------------------------------------------------

CREATE TABLE tenant (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL CHECK (name <> ''),
    settings TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(settings))
) STRICT;

CREATE TABLE building (
    id INTEGER PRIMARY KEY,
    tenant_id INTEGER NOT NULL REFERENCES tenant (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (name <> ''),
    -- IANA name such as Europe/Brussels; never a fixed offset, because of
    -- daylight saving time.
    timezone TEXT NOT NULL CHECK (timezone GLOB '*/*' OR timezone = 'UTC'),
    plan_version INTEGER NOT NULL DEFAULT 0 CHECK (plan_version >= 0)
) STRICT;

CREATE INDEX building_tenant_id ON building (tenant_id);

CREATE TABLE level (
    id INTEGER PRIMARY KEY,
    building_id INTEGER NOT NULL REFERENCES building (id) ON DELETE CASCADE,
    -- Decimal sort and uniqueness key: -1, 0, 1, 2, 3, 3.5, 4.
    ordinal REAL NOT NULL,
    name TEXT NOT NULL CHECK (name <> ''),
    elevation_m REAL NOT NULL,
    outline TEXT NOT NULL CHECK (json_valid(outline)),
    UNIQUE (building_id, ordinal)
) STRICT;

-- Geometry -----------------------------------------------------------------

CREATE TABLE wall (
    id INTEGER PRIMARY KEY,
    level_id INTEGER NOT NULL REFERENCES level (id) ON DELETE CASCADE,
    path TEXT NOT NULL CHECK (json_valid(path)),
    thickness_m REAL NOT NULL CHECK (thickness_m > 0),
    kind TEXT NOT NULL CHECK (kind IN ('exterior', 'interior'))
) STRICT;

CREATE INDEX wall_level_id ON wall (level_id);

CREATE TABLE zone (
    id INTEGER PRIMARY KEY,
    level_id INTEGER NOT NULL REFERENCES level (id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('main_aisle', 'room', 'stairwell', 'elevator_shaft')),
    polygon TEXT NOT NULL CHECK (json_valid(polygon)),
    name TEXT
) STRICT;

CREATE INDEX zone_level_id ON zone (level_id);

-- Location -----------------------------------------------------------------

CREATE TABLE aisle (
    id INTEGER PRIMARY KEY,
    level_id INTEGER NOT NULL REFERENCES level (id) ON DELETE CASCADE,
    -- The letter in every rack code along the aisle ("K").
    code TEXT NOT NULL CHECK (code <> ''),
    width_m REAL NOT NULL CHECK (width_m > 0),
    UNIQUE (level_id, code)
) STRICT;

CREATE TABLE rack (
    id INTEGER PRIMARY KEY,
    level_id INTEGER NOT NULL REFERENCES level (id) ON DELETE CASCADE,
    -- The aisle the rack is reached from; NULL for free-standing tables and
    -- displays.
    aisle_id INTEGER REFERENCES aisle (id) ON DELETE SET NULL,
    code TEXT NOT NULL CHECK (code <> ''),
    kind TEXT NOT NULL CHECK (kind IN ('rack', 'head_rack', 'table', 'display_case')),
    -- Links the two back-to-back halves of one physical unit.
    group_id INTEGER,
    x REAL NOT NULL,
    y REAL NOT NULL,
    width_m REAL NOT NULL CHECK (width_m > 0),
    depth_m REAL NOT NULL CHECK (depth_m > 0),
    rotation_deg REAL NOT NULL DEFAULT 0 CHECK (rotation_deg >= 0 AND rotation_deg < 360),
    valid_from TEXT CHECK (valid_from GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]T[0-2][0-9]:[0-5][0-9]:[0-5][0-9]Z'),
    valid_to TEXT CHECK (valid_to GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]T[0-2][0-9]:[0-5][0-9]:[0-5][0-9]Z'),
    UNIQUE (level_id, code),
    CHECK (valid_from IS NULL OR valid_to IS NULL OR valid_to > valid_from)
) STRICT;

CREATE INDEX rack_aisle_id ON rack (aisle_id);

-- Graph --------------------------------------------------------------------

CREATE TABLE vertical_connector (
    id INTEGER PRIMARY KEY,
    building_id INTEGER NOT NULL REFERENCES building (id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('stairs', 'elevator', 'ramp')),
    name TEXT NOT NULL CHECK (name <> ''),
    -- Time to climb or ride one level; stairs and elevators only (a ramp
    -- costs its length divided by the walking speed).
    level_time_s REAL CHECK (level_time_s > 0),
    -- Average time waiting for the elevator; elevators only.
    wait_time_s REAL CHECK (wait_time_s >= 0),
    CHECK ((kind IN ('stairs', 'elevator')) = (level_time_s IS NOT NULL)),
    CHECK ((kind = 'elevator') = (wait_time_s IS NOT NULL))
) STRICT;

CREATE INDEX vertical_connector_building_id ON vertical_connector (building_id);

CREATE TABLE node (
    id INTEGER PRIMARY KEY,
    level_id INTEGER NOT NULL REFERENCES level (id) ON DELETE CASCADE,
    x REAL NOT NULL,
    y REAL NOT NULL,
    -- A stop of a stairwell, elevator or ramp is a `connector` node; the
    -- connector says which of the three it is.
    kind TEXT NOT NULL CHECK (kind IN ('junction', 'entrance', 'door', 'access_point', 'connector')),
    label TEXT,
    -- A connector's stops are removed with it (and their edges with them).
    connector_id INTEGER REFERENCES vertical_connector (id) ON DELETE CASCADE,
    CHECK ((kind = 'connector') = (connector_id IS NOT NULL))
) STRICT;

CREATE INDEX node_level_id ON node (level_id);
CREATE INDEX node_connector_id ON node (connector_id);

CREATE TABLE edge (
    id INTEGER PRIMARY KEY,
    from_node INTEGER NOT NULL REFERENCES node (id) ON DELETE CASCADE,
    to_node INTEGER NOT NULL REFERENCES node (id) ON DELETE CASCADE,
    kind TEXT NOT NULL CHECK (kind IN ('corridor', 'door', 'step', 'stairs', 'ramp', 'elevator')),
    -- Computed from the node coordinates, never typed in.
    length_m REAL NOT NULL CHECK (length_m >= 0),
    -- Only for stairs and elevators, whose walking length differs from the
    -- straight line between their nodes.
    length_override_m REAL CHECK (length_override_m >= 0),
    -- Effective width; reduced by a temporary table in the aisle.
    width_m REAL NOT NULL CHECK (width_m > 0),
    step_count INTEGER NOT NULL DEFAULT 0 CHECK (step_count >= 0),
    slope_pct REAL NOT NULL DEFAULT 0 CHECK (slope_pct >= 0),
    door_type TEXT CHECK (door_type IN ('open', 'automatic', 'manual')),
    one_way INTEGER NOT NULL DEFAULT 0 CHECK (one_way IN (0, 1)),
    -- At least 1, so the A* heuristic (distance / walking speed) never
    -- overestimates the real cost.
    cost_factor REAL NOT NULL DEFAULT 1 CHECK (cost_factor >= 1),
    status TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'closed')),
    CHECK (from_node <> to_node),
    -- Steps and stairs always have steps, and nothing else has any. This is
    -- what keeps stairs out of every profile that does not allow steps.
    CHECK ((kind IN ('step', 'stairs')) = (step_count > 0)),
    CHECK ((kind = 'door') = (door_type IS NOT NULL)),
    CHECK (length_override_m IS NULL OR kind IN ('stairs', 'elevator'))
) STRICT;

CREATE INDEX edge_from_node ON edge (from_node);
CREATE INDEX edge_to_node ON edge (to_node);

CREATE TABLE rack_access (
    id INTEGER PRIMARY KEY,
    rack_id INTEGER NOT NULL REFERENCES rack (id) ON DELETE CASCADE,
    node_id INTEGER NOT NULL REFERENCES node (id) ON DELETE CASCADE,
    label TEXT,
    UNIQUE (rack_id, node_id)
) STRICT;

CREATE INDEX rack_access_node_id ON rack_access (node_id);

CREATE TABLE qr_code (
    -- Non-guessable code printed on the sticker. A code is never reused: the
    -- row is only removed together with its building (and its stickers), and
    -- a code that goes out of use is retired instead.
    code TEXT PRIMARY KEY CHECK (code <> ''),
    -- The building the sticker hangs in; stays known after retirement, so the
    -- PWA can say the code is no longer valid in that building.
    building_id INTEGER NOT NULL REFERENCES building (id) ON DELETE CASCADE,
    -- NULL for a printed sticker that is not assigned yet, and for a retired code.
    node_id INTEGER REFERENCES node (id) ON DELETE SET NULL,
    printed_at TEXT CHECK (printed_at GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]T[0-2][0-9]:[0-5][0-9]:[0-5][0-9]Z'),
    -- When the code went out of use; the PWA then says the code is no longer valid.
    retired_at TEXT CHECK (retired_at GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]T[0-2][0-9]:[0-5][0-9]:[0-5][0-9]Z'),
    -- A retired code points to no node.
    CHECK (retired_at IS NULL OR node_id IS NULL)
) STRICT;

CREATE INDEX qr_code_building_id ON qr_code (building_id);
CREATE INDEX qr_code_node_id ON qr_code (node_id);

-- Retires a code when it loses its node: when the node is deleted (the
-- foreign key sets node_id to NULL) or when the code is unassigned.
CREATE TRIGGER qr_code_retire_when_unassigned
AFTER UPDATE OF node_id ON qr_code
WHEN OLD.node_id IS NOT NULL AND NEW.node_id IS NULL AND NEW.retired_at IS NULL
BEGIN
    UPDATE qr_code
    SET retired_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
    WHERE code = NEW.code;
END;

-- A retired code is final: it can never point to a node again.
CREATE TRIGGER qr_code_keep_retired
BEFORE UPDATE ON qr_code
WHEN OLD.retired_at IS NOT NULL
BEGIN
    SELECT RAISE(ABORT, 'a retired QR code cannot be changed');
END;

-- A code is only deleted together with its building. During that cascade
-- the building row is already gone, so the check lets it through.
CREATE TRIGGER qr_code_keep_rows
BEFORE DELETE ON qr_code
WHEN EXISTS (SELECT 1 FROM building WHERE id = OLD.building_id)
BEGIN
    SELECT RAISE(ABORT, 'a QR code is never deleted; retire it instead');
END;

-- Content ------------------------------------------------------------------

CREATE TABLE item (
    id INTEGER PRIMARY KEY,
    tenant_id INTEGER NOT NULL REFERENCES tenant (id) ON DELETE CASCADE,
    -- Defined by the tenant: book, product, artwork, ...
    type TEXT NOT NULL CHECK (type <> ''),
    title TEXT NOT NULL CHECK (title <> ''),
    -- For example an ISBN.
    external_id TEXT,
    meta TEXT NOT NULL DEFAULT '{}' CHECK (json_valid(meta)),
    UNIQUE (tenant_id, external_id)
) STRICT;

CREATE TABLE placement (
    id INTEGER PRIMARY KEY,
    item_id INTEGER NOT NULL REFERENCES item (id) ON DELETE CASCADE,
    rack_id INTEGER NOT NULL REFERENCES rack (id) ON DELETE CASCADE,
    copies INTEGER NOT NULL DEFAULT 1 CHECK (copies >= 1),
    -- With a time window, a temporary placement that overrides the permanent
    -- one while it lasts.
    valid_from TEXT CHECK (valid_from GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]T[0-2][0-9]:[0-5][0-9]:[0-5][0-9]Z'),
    valid_to TEXT CHECK (valid_to GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]T[0-2][0-9]:[0-5][0-9]:[0-5][0-9]Z'),
    -- Last change, so clients can fetch only what changed (changes-and-scaling.md).
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
        CHECK (updated_at GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]T[0-2][0-9]:[0-5][0-9]:[0-5][0-9]Z'),
    CHECK (valid_from IS NULL OR valid_to IS NULL OR valid_to > valid_from)
) STRICT;

CREATE INDEX placement_item_id ON placement (item_id);
CREATE INDEX placement_rack_id ON placement (rack_id);
CREATE INDEX placement_updated_at ON placement (updated_at);

-- Keeps updated_at current on every change. The trigger's own UPDATE does
-- not fire it again, because recursive triggers are off by default.
CREATE TRIGGER placement_touch_updated_at
AFTER UPDATE ON placement
BEGIN
    UPDATE placement
    SET updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
    WHERE id = NEW.id;
END;

-- Administration -----------------------------------------------------------

CREATE TABLE route_profile (
    id INTEGER PRIMARY KEY,
    tenant_id INTEGER NOT NULL REFERENCES tenant (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (name <> ''),
    allow_steps INTEGER NOT NULL CHECK (allow_steps IN (0, 1)),
    allow_stairs INTEGER NOT NULL CHECK (allow_stairs IN (0, 1)),
    -- NULL means no limit.
    max_slope_pct REAL CHECK (max_slope_pct >= 0),
    -- NULL means no limit.
    min_width_m REAL CHECK (min_width_m > 0),
    elevator_penalty_s REAL NOT NULL DEFAULT 0 CHECK (elevator_penalty_s >= 0),
    walking_speed_m_s REAL NOT NULL CHECK (walking_speed_m_s > 0),
    UNIQUE (tenant_id, name)
) STRICT;

CREATE TABLE closure (
    id INTEGER PRIMARY KEY,
    level_id INTEGER NOT NULL REFERENCES level (id) ON DELETE CASCADE,
    -- An exhibition area; NULL when the closure only lists edges.
    polygon TEXT CHECK (json_valid(polygon)),
    reason TEXT NOT NULL CHECK (reason <> ''),
    valid_from TEXT NOT NULL CHECK (valid_from GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]T[0-2][0-9]:[0-5][0-9]:[0-5][0-9]Z'),
    valid_to TEXT NOT NULL CHECK (valid_to GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]T[0-2][0-9]:[0-5][0-9]:[0-5][0-9]Z'),
    CHECK (valid_to > valid_from)
) STRICT;

CREATE INDEX closure_level_id ON closure (level_id);

-- The edges a closure blocks: listed by hand, or flagged when an exhibition
-- polygon is published.
CREATE TABLE closure_edge (
    closure_id INTEGER NOT NULL REFERENCES closure (id) ON DELETE CASCADE,
    edge_id INTEGER NOT NULL REFERENCES edge (id) ON DELETE CASCADE,
    PRIMARY KEY (closure_id, edge_id)
) STRICT;

CREATE INDEX closure_edge_edge_id ON closure_edge (edge_id);

CREATE TABLE plan_revision (
    id INTEGER PRIMARY KEY,
    building_id INTEGER NOT NULL REFERENCES building (id) ON DELETE CASCADE,
    version INTEGER NOT NULL CHECK (version >= 1),
    status TEXT NOT NULL CHECK (status IN ('draft', 'published')),
    author TEXT NOT NULL CHECK (author <> ''),
    published_at TEXT CHECK (published_at GLOB '[0-9][0-9][0-9][0-9]-[0-1][0-9]-[0-3][0-9]T[0-2][0-9]:[0-5][0-9]:[0-5][0-9]Z'),
    UNIQUE (building_id, version),
    CHECK ((status = 'published') = (published_at IS NOT NULL))
) STRICT;
