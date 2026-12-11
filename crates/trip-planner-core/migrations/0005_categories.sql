CREATE TABLE IF NOT EXISTS categories (
    id TEXT PRIMARY KEY,
    trip_id TEXT NOT NULL REFERENCES trips(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    color TEXT NOT NULL DEFAULT 'sky',
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_categories_trip_id ON categories(trip_id, sort_order);
CREATE UNIQUE INDEX IF NOT EXISTS idx_categories_trip_name_unique ON categories(trip_id, LOWER(TRIM(name)));

ALTER TABLE cards ADD COLUMN category_id TEXT REFERENCES categories(id) ON DELETE SET NULL;
CREATE INDEX IF NOT EXISTS idx_cards_trip_category ON cards(trip_id, category_id);

INSERT OR IGNORE INTO categories (id, trip_id, name, color, sort_order, created_at, updated_at)
SELECT id || '-cat-places-to-go', id, 'Places to Go', 'sky', 0, created_at, updated_at FROM trips;

INSERT OR IGNORE INTO categories (id, trip_id, name, color, sort_order, created_at, updated_at)
SELECT id || '-cat-places-to-eat', id, 'Places to Eat', 'peach', 1, created_at, updated_at FROM trips;

INSERT OR IGNORE INTO categories (id, trip_id, name, color, sort_order, created_at, updated_at)
SELECT id || '-cat-places-to-stay', id, 'Places to Stay', 'lavender', 2, created_at, updated_at FROM trips;
