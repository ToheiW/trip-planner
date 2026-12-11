ALTER TABLE trips ADD COLUMN default_travel_mode TEXT NOT NULL DEFAULT 'driving' CHECK (default_travel_mode IN ('driving', 'transit', 'walking'));
ALTER TABLE trips ADD COLUMN distance_unit TEXT NOT NULL DEFAULT 'km' CHECK (distance_unit IN ('km', 'mi'));

ALTER TABLE cards ADD COLUMN location_name TEXT;
ALTER TABLE cards ADD COLUMN location_address TEXT;
ALTER TABLE cards ADD COLUMN location_lat REAL;
ALTER TABLE cards ADD COLUMN location_lng REAL CHECK (
    (
        location_name IS NULL
        AND location_address IS NULL
        AND location_lat IS NULL
        AND location_lng IS NULL
    )
    OR (
        location_name IS NOT NULL
        AND LENGTH(TRIM(location_name)) > 0
        AND location_lat IS NOT NULL
        AND location_lng IS NOT NULL
        AND location_lat >= -90.0 AND location_lat <= 90.0
        AND location_lng >= -180.0 AND location_lng <= 180.0
    )
);

ALTER TABLE schedule_entries ADD COLUMN location_name TEXT;
ALTER TABLE schedule_entries ADD COLUMN location_address TEXT;
ALTER TABLE schedule_entries ADD COLUMN location_lat REAL;
ALTER TABLE schedule_entries ADD COLUMN location_lng REAL CHECK (
    (
        location_name IS NULL
        AND location_address IS NULL
        AND location_lat IS NULL
        AND location_lng IS NULL
    )
    OR (
        location_name IS NOT NULL
        AND LENGTH(TRIM(location_name)) > 0
        AND location_lat IS NOT NULL
        AND location_lng IS NOT NULL
        AND location_lat >= -90.0 AND location_lat <= 90.0
        AND location_lng >= -180.0 AND location_lng <= 180.0
    )
);
ALTER TABLE schedule_entries ADD COLUMN travel_mode_override TEXT CHECK (
    travel_mode_override IS NULL
    OR travel_mode_override IN ('driving', 'transit', 'walking')
);

CREATE TABLE IF NOT EXISTS route_cache (
    origin_lat_e5 INTEGER NOT NULL,
    origin_lng_e5 INTEGER NOT NULL,
    dest_lat_e5 INTEGER NOT NULL,
    dest_lng_e5 INTEGER NOT NULL,
    travel_mode TEXT NOT NULL CHECK (travel_mode IN ('driving', 'transit', 'walking')),
    distance_meters INTEGER NOT NULL CHECK (distance_meters >= 0),
    duration_seconds INTEGER NOT NULL CHECK (duration_seconds >= 0),
    fetched_at TEXT NOT NULL,
    PRIMARY KEY (origin_lat_e5, origin_lng_e5, dest_lat_e5, dest_lng_e5, travel_mode)
);
