CREATE TABLE IF NOT EXISTS trips (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    start_date TEXT,
    camera_x REAL NOT NULL DEFAULT 0.0,
    camera_y REAL NOT NULL DEFAULT 0.0,
    camera_zoom REAL NOT NULL DEFAULT 1.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS schedule_days (
    id TEXT PRIMARY KEY,
    trip_id TEXT NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    sort_order INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_schedule_days_trip_id ON schedule_days(trip_id, sort_order);

CREATE TABLE IF NOT EXISTS sections (
    id TEXT PRIMARY KEY,
    day_id TEXT NOT NULL REFERENCES schedule_days(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    is_default_all_day INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sections_day_id ON sections(day_id, sort_order);
