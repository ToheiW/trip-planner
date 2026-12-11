use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use super::canvas::VALID_GROUP_COLORS;
use super::trips::ensure_trip_exists;
use super::types::{
    Category, CreateCategoryInput, DeleteCategoryResult, UpdateCategoryFieldsInput,
    UpdateCategoryInput, VaultError,
};
use super::VaultService;

pub const DEFAULT_CATEGORIES: &[(&str, &str)] = &[
    ("Places to Go", "sky"),
    ("Places to Eat", "peach"),
    ("Places to Stay", "lavender"),
];

pub fn validate_category_color(color: Option<&str>) -> Result<String, VaultError> {
    match color {
        None => Ok("sky".to_string()),
        Some(raw) => {
            let normalized = raw.trim().to_ascii_lowercase();
            if VALID_GROUP_COLORS.contains(&normalized.as_str()) {
                Ok(normalized)
            } else {
                Err(VaultError::Validation(format!(
                    "Invalid Category color '{raw}'; expected one of: {}",
                    VALID_GROUP_COLORS.join(", ")
                )))
            }
        }
    }
}

fn validate_category_name(raw: &str) -> Result<String, VaultError> {
    let trimmed = raw.trim().to_string();
    if trimmed.is_empty() {
        return Err(VaultError::Validation(
            "Category name cannot be empty".into(),
        ));
    }
    Ok(trimmed)
}

impl VaultService {
    pub fn list_categories(&self, trip_id: &str) -> Result<Vec<Category>, VaultError> {
        self.with_read_tx(|tx| {
            ensure_trip_exists(tx, trip_id)?;
            load_categories(tx, trip_id)
        })
    }

    pub fn create_category(&self, input: CreateCategoryInput) -> Result<Category, VaultError> {
        let name = validate_category_name(&input.name)?;
        let color = validate_category_color(input.color.as_deref())?;

        self.with_tx(|tx, _effects| {
            ensure_trip_exists(tx, &input.trip_id)?;
            ensure_unique_category_name(tx, &input.trip_id, &name, None)?;

            let next_sort_order: i64 = tx.query_row(
                "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM categories WHERE trip_id = ?1",
                params![input.trip_id],
                |row| row.get(0),
            )?;

            let category_id = Uuid::new_v4().to_string();
            let now = Utc::now().to_rfc3339();
            tx.execute(
                "INSERT INTO categories (id, trip_id, name, color, sort_order, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![category_id, input.trip_id, name, color, next_sort_order, now],
            )?;

            fetch_category_row(tx, &category_id)
        })
    }

    pub fn update_category(&self, input: UpdateCategoryInput) -> Result<Category, VaultError> {
        let name = validate_category_name(&input.name)?;
        let color = validate_category_color(Some(&input.color))?;

        self.with_tx(|tx, _effects| {
            let existing = fetch_category_row(tx, &input.id)?;
            ensure_unique_category_name(tx, &existing.trip_id, &name, Some(&existing.id))?;

            let now = Utc::now().to_rfc3339();
            tx.execute(
                "UPDATE categories SET name = ?1, color = ?2, updated_at = ?3 WHERE id = ?4",
                params![name, color, now, existing.id],
            )?;

            fetch_category_row(tx, &existing.id)
        })
    }

    pub fn update_category_fields(
        &self,
        input: UpdateCategoryFieldsInput,
    ) -> Result<Category, VaultError> {
        let validated_name = match input.name.as_deref() {
            Some(raw) => Some(validate_category_name(raw)?),
            None => None,
        };
        let validated_color = match input.color.as_deref() {
            Some(raw) => Some(validate_category_color(Some(raw))?),
            None => None,
        };

        self.with_tx(|tx, _effects| {
            let existing = fetch_category_row(tx, &input.id)?;
            let name = validated_name.unwrap_or(existing.name);
            let color = validated_color.unwrap_or(existing.color);
            ensure_unique_category_name(tx, &existing.trip_id, &name, Some(&existing.id))?;

            let now = Utc::now().to_rfc3339();
            tx.execute(
                "UPDATE categories SET name = ?1, color = ?2, updated_at = ?3 WHERE id = ?4",
                params![name, color, now, existing.id],
            )?;

            fetch_category_row(tx, &existing.id)
        })
    }

    pub fn delete_category(&self, category_id: &str) -> Result<(), VaultError> {
        self.delete_category_with_summary(category_id)?;
        Ok(())
    }

    pub fn delete_category_with_summary(
        &self,
        category_id: &str,
    ) -> Result<DeleteCategoryResult, VaultError> {
        self.with_tx(|tx, _effects| {
            let existing = fetch_category_row(tx, category_id)?;
            let now = Utc::now().to_rfc3339();
            let cleared_card_count = tx.execute(
                "UPDATE cards SET category_id = NULL, updated_at = ?1 WHERE category_id = ?2",
                params![now, existing.id],
            )?;
            let cleared_entry_count = tx.execute(
                "UPDATE schedule_entries SET category_id = NULL WHERE category_id = ?1",
                params![existing.id],
            )?;
            tx.execute("DELETE FROM categories WHERE id = ?1", params![existing.id])?;

            Ok(DeleteCategoryResult {
                deleted_category_id: existing.id,
                cleared_card_count,
                cleared_entry_count,
            })
        })
    }
}

pub(super) fn seed_default_categories_in_tx(
    tx: &Connection,
    trip_id: &str,
    now: &str,
) -> Result<(), VaultError> {
    for (sort_order, (name, color)) in DEFAULT_CATEGORIES.iter().enumerate() {
        let category_id = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO categories (id, trip_id, name, color, sort_order, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![category_id, trip_id, name, color, sort_order as i64, now],
        )?;
    }
    Ok(())
}

pub(super) fn load_categories(
    conn: &Connection,
    trip_id: &str,
) -> Result<Vec<Category>, VaultError> {
    let mut stmt = conn.prepare(
        "SELECT id, trip_id, name, color, sort_order, created_at, updated_at
         FROM categories
         WHERE trip_id = ?1
         ORDER BY sort_order ASC, created_at ASC, id ASC",
    )?;
    let rows = stmt.query_map(params![trip_id], row_to_category)?;
    let mut categories = Vec::new();
    for row in rows {
        categories.push(row?);
    }
    Ok(categories)
}

pub(super) fn ensure_category_in_trip(
    conn: &Connection,
    category_id: &str,
    trip_id: &str,
) -> Result<(), VaultError> {
    let category_trip_id: Option<String> = conn
        .query_row(
            "SELECT trip_id FROM categories WHERE id = ?1",
            params![category_id],
            |row| row.get(0),
        )
        .optional()?;
    match category_trip_id {
        None => Err(VaultError::NotFound(format!(
            "Category {category_id} not found"
        ))),
        Some(ct) if ct != trip_id => Err(VaultError::Validation(
            "Category belongs to a different trip".into(),
        )),
        _ => Ok(()),
    }
}

fn ensure_unique_category_name(
    conn: &Connection,
    trip_id: &str,
    name: &str,
    exclude_id: Option<&str>,
) -> Result<(), VaultError> {
    let exists: bool = match exclude_id {
        Some(id) => conn.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM categories
                WHERE trip_id = ?1 AND LOWER(TRIM(name)) = LOWER(?2) AND id != ?3
             )",
            params![trip_id, name, id],
            |row| row.get(0),
        )?,
        None => conn.query_row(
            "SELECT EXISTS(
                SELECT 1 FROM categories
                WHERE trip_id = ?1 AND LOWER(TRIM(name)) = LOWER(?2)
             )",
            params![trip_id, name],
            |row| row.get(0),
        )?,
    };
    if exists {
        return Err(VaultError::Validation(format!(
            "Category '{name}' already exists in this Trip"
        )));
    }
    Ok(())
}

fn fetch_category_row(conn: &Connection, category_id: &str) -> Result<Category, VaultError> {
    conn.query_row(
        "SELECT id, trip_id, name, color, sort_order, created_at, updated_at
         FROM categories
         WHERE id = ?1",
        params![category_id],
        row_to_category,
    )
    .map_err(|e| match e {
        rusqlite::Error::QueryReturnedNoRows => {
            VaultError::NotFound(format!("Category {category_id} not found"))
        }
        other => VaultError::Db(other),
    })
}

pub(super) fn row_to_category(row: &rusqlite::Row<'_>) -> rusqlite::Result<Category> {
    Ok(Category {
        id: row.get(0)?,
        trip_id: row.get(1)?,
        name: row.get(2)?,
        color: row.get(3)?,
        sort_order: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}
