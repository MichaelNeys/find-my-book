-- Reference data for every fresh database: a demo tenant and its default
-- route profiles (docs/development.md, "Test data").
--
-- The thresholds are placeholders until they are checked against the Flemish
-- accessibility regulation (gewestelijke stedenbouwkundige verordening
-- toegankelijkheid); each organisation can change them afterwards.

INSERT INTO tenant (id, name) VALUES (1, 'Demo library');

INSERT INTO route_profile
    (tenant_id, name, allow_steps, allow_stairs, max_slope_pct, min_width_m,
     elevator_penalty_s, walking_speed_m_s)
VALUES
    -- Takes the stairs unless the elevator is clearly faster.
    (1, 'default', 1, 1, NULL, NULL, 30, 1.3),
    -- No steps or stairs, gentle ramps, room for a wheelchair.
    (1, 'wheelchair', 0, 0, 5, 0.9, 0, 1.0),
    -- For prams, walkers and trolleys: no steps or stairs, less strict.
    (1, 'step_free', 0, 0, 8, 0.8, 0, 1.2);
