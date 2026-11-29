PRAGMA foreign_keys = ON;

CREATE TABLE _migrations (
    version INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL
);

CREATE TABLE trips (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    start_date TEXT,
    camera_x REAL NOT NULL DEFAULT 0.0,
    camera_y REAL NOT NULL DEFAULT 0.0,
    camera_zoom REAL NOT NULL DEFAULT 1.0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    camera_initialized INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE schedule_days (
    id TEXT PRIMARY KEY,
    trip_id TEXT NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    sort_order INTEGER NOT NULL
);

CREATE TABLE sections (
    id TEXT PRIMARY KEY,
    day_id TEXT NOT NULL REFERENCES schedule_days(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    is_default_all_day INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL
);

CREATE TABLE schedule_entries (
    id TEXT PRIMARY KEY,
    section_id TEXT NOT NULL REFERENCES sections(id) ON DELETE CASCADE,
    card_id TEXT,
    title TEXT,
    notes TEXT,
    sort_order INTEGER NOT NULL
);

CREATE TABLE cards (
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

CREATE TABLE groups (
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

CREATE INDEX idx_schedule_days_trip_id ON schedule_days(trip_id, sort_order);
CREATE INDEX idx_sections_day_id ON sections(day_id, sort_order);
CREATE INDEX idx_schedule_entries_section_id ON schedule_entries(section_id, sort_order);
CREATE INDEX idx_cards_trip_id ON cards(trip_id);
CREATE INDEX idx_groups_trip_id ON groups(trip_id);
CREATE INDEX idx_groups_parent_id ON groups(parent_group_id, sort_order);

INSERT INTO _migrations (version, applied_at) VALUES
    (1, '2026-01-01 00:00:00'),
    (2, '2026-01-01 00:00:00'),
    (3, '2026-01-01 00:00:00'),
    (4, '2026-01-01 00:00:00');

INSERT INTO trips (
    id, title, start_date, camera_x, camera_y, camera_zoom,
    created_at, updated_at, camera_initialized
) VALUES (
    'existing-trip', 'Saved Siquijor Trip', '2026-06-12', 24.0, -18.0, 1.2,
    '2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z', 1
);

INSERT INTO schedule_days (id, trip_id, sort_order)
VALUES ('existing-day', 'existing-trip', 0);

INSERT INTO sections (id, day_id, name, is_default_all_day, sort_order)
VALUES ('existing-section', 'existing-day', 'All-Day', 1, 0);

INSERT INTO groups (
    id, trip_id, parent_group_id, title, color, sort_order,
    pos_x, pos_y, wrap_width, created_at, updated_at
) VALUES (
    'existing-group', 'existing-trip', NULL, 'Stay', 'mint', 0,
    100.0, 120.0, 480.0, '2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z'
);

INSERT INTO cards (
    id, trip_id, group_id, sort_order, title, notes, source_url, image_path,
    image_fit, pos_x, pos_y, width, image_height, created_at, updated_at
) VALUES (
    'existing-card', 'existing-trip', 'existing-group', 0, 'Coco Grove',
    'Saved before the snapshot boundary', 'https://example.com/coco-grove',
    'assets/existing-trip/coco-grove.webp', 'fit', 12.0, 20.0, 260.0, 180.0,
    '2026-01-01T00:00:00Z', '2026-01-02T00:00:00Z'
);

INSERT INTO schedule_entries (id, section_id, card_id, title, notes, sort_order)
VALUES (
    'existing-entry', 'existing-section', 'existing-card', NULL,
    'Check in after 2pm', 0
);
