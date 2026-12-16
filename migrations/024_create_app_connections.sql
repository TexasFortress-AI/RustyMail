-- The other apps this one talks to, as set up on the dashboard's Connect screen.
-- One row per connected app; no row means not connected.
CREATE TABLE IF NOT EXISTS app_connections (
    app TEXT PRIMARY KEY,            -- todo_tooling
    url TEXT NOT NULL,               -- where the app is reached
    token TEXT NOT NULL,             -- encrypted like account passwords (ENC:v1:...)
    connected_at TIMESTAMP NOT NULL,
    checked_at TIMESTAMP,            -- when the connection was last tried
    last_error TEXT                  -- what that try said, if it failed
);
