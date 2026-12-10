CREATE TABLE IF NOT EXISTS groups (
    id TEXT PRIMARY KEY,
    trip_id TEXT NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    parent_group_id TEXT REFERENCES groups(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    color TEXT NOT NULL DEFAULT 'sky',
    sort_order INTEGER NOT NULL DEFAULT 0,
    pos_x REAL NOT NULL DEFAULT 0.0,
    pos_y REAL NOT NULL DEFAULT 0.0,
    wrap_width REAL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_groups_trip_id ON groups(trip_id);
CREATE INDEX IF NOT EXISTS idx_groups_parent_id ON groups(parent_group_id, sort_order);
