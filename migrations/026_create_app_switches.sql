-- Whether each of the other apps this one can talk to is in use. Every one is off
-- until its owner turns it on (the dashboard's Connect screen), and stays as it was
-- left across restarts. No row means off.
CREATE TABLE IF NOT EXISTS app_switches (
    app TEXT PRIMARY KEY,            -- todo_tooling
    is_on BOOLEAN NOT NULL DEFAULT 0,
    changed_at TIMESTAMP NOT NULL
);
