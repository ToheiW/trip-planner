ALTER TABLE trips ADD COLUMN camera_initialized INTEGER NOT NULL DEFAULT 0;

CREATE TABLE IF NOT EXISTS cards (
    id TEXT PRIMARY KEY,
    trip_id TEXT NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    group_id TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    title TEXT,
    notes TEXT,
    source_url TEXT,
    image_path TEXT,
    image_fit TEXT NOT NULL DEFAULT 'fill',
    pos_x REAL NOT NULL DEFAULT 0.0,
    pos_y REAL NOT NULL DEFAULT 0.0,
    width REAL NOT NULL DEFAULT 240.0,
    image_height REAL NOT NULL DEFAULT 160.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cards_trip_id ON cards(trip_id);
