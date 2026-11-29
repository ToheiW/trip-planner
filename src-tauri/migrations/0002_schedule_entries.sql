CREATE TABLE IF NOT EXISTS schedule_entries (
    id TEXT PRIMARY KEY,
    section_id TEXT NOT NULL REFERENCES sections(id) ON DELETE CASCADE,
    card_id TEXT,
    title TEXT,
    notes TEXT,
    sort_order INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_schedule_entries_section_id ON schedule_entries(section_id, sort_order);
