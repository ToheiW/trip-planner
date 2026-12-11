ALTER TABLE trips ADD COLUMN currency TEXT NOT NULL DEFAULT 'CNY';
ALTER TABLE trips ADD COLUMN budget_minor INTEGER CHECK (budget_minor IS NULL OR budget_minor >= 0);

ALTER TABLE cards ADD COLUMN price_min_minor INTEGER CHECK (price_min_minor IS NULL OR price_min_minor >= 0);
ALTER TABLE cards ADD COLUMN price_max_minor INTEGER CHECK (
    (price_min_minor IS NULL AND price_max_minor IS NULL)
    OR (
        price_min_minor IS NOT NULL
        AND price_max_minor IS NOT NULL
        AND price_min_minor >= 0
        AND price_max_minor >= price_min_minor
    )
);

ALTER TABLE schedule_entries ADD COLUMN price_min_minor INTEGER CHECK (price_min_minor IS NULL OR price_min_minor >= 0);
ALTER TABLE schedule_entries ADD COLUMN price_max_minor INTEGER CHECK (
    (price_min_minor IS NULL AND price_max_minor IS NULL)
    OR (
        price_min_minor IS NOT NULL
        AND price_max_minor IS NOT NULL
        AND price_min_minor >= 0
        AND price_max_minor >= price_min_minor
    )
);
ALTER TABLE schedule_entries ADD COLUMN category_id TEXT REFERENCES categories(id) ON DELETE SET NULL;
CREATE INDEX IF NOT EXISTS idx_schedule_entries_category_id ON schedule_entries(category_id);
