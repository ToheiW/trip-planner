use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::{Duration, NaiveDate};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use uuid::Uuid;

use crate::vault::{
    absolutize_path, card_display_title, decode_image_with_limits, expand_tilde_path,
    resolve_vault_asset_path, schedule_entry_display_title, Card, Category, FullTripSnapshot,
    Group, ScheduleDay, ScheduleEntry, VaultError, VaultService,
};

const MAX_EXPORT_IMAGE_WIDTH: u32 = 800;
const EXPORT_JPEG_QUALITY: u8 = 82;

impl VaultService {
    /// Generates a self-contained, mobile-friendly, print-ready HTML Itinerary
    /// for the given Trip.
    pub fn export_itinerary_html(
        &self,
        trip_id: &str,
        include_backup_ideas: bool,
    ) -> Result<String, VaultError> {
        let snapshot = self.load_full_trip_snapshot(trip_id)?;
        Ok(render_itinerary_html(
            self.vault_root(),
            &snapshot,
            include_backup_ideas,
        ))
    }

    /// Generates a self-contained HTML Itinerary for the given Trip and writes it
    /// directly to disk (to `output_path` if provided, or `~/Downloads/<trip-slug>-itinerary.html`).
    /// Returns the written path and byte count.
    pub fn export_itinerary_html_to_file(
        &self,
        trip_id: &str,
        output_path: Option<&str>,
        include_backup_ideas: bool,
    ) -> Result<(PathBuf, usize), VaultError> {
        // Validate explicit output_path before loading or writing
        let explicit_path = match output_path {
            Some(raw) => {
                let trimmed = raw.trim();
                if trimmed.is_empty() {
                    return Err(VaultError::Validation(
                        "output_path cannot be empty".into(),
                    ));
                }
                let expanded = absolutize_path(expand_tilde_path(trimmed)?)?;
                validate_itinerary_export_path(self.vault_root(), &expanded)?;
                Some(expanded)
            }
            None => None,
        };

        let snapshot = self.load_full_trip_snapshot(trip_id)?;
        let target_path = match explicit_path {
            Some(path) => path,
            None => {
                let default_path = default_itinerary_export_path(&snapshot.trip.title)?;
                validate_itinerary_export_path(self.vault_root(), &default_path)?;
                default_path
            }
        };

        let parent = target_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or_else(|| {
                VaultError::Validation(format!(
                    "output_path must include a parent directory: {}",
                    target_path.display()
                ))
            })?;
        fs::create_dir_all(parent)?;

        // Re-validate after creating parent directories so canonical boundary checks include them.
        validate_itinerary_export_path(self.vault_root(), &target_path)?;

        let html = render_itinerary_html(self.vault_root(), &snapshot, include_backup_ideas);
        let bytes = html.as_bytes();
        write_file_atomically(parent, &target_path, bytes)?;
        Ok((target_path, bytes.len()))
    }

    #[cfg(test)]
    fn export_itinerary_html_after_canvas_read<F>(
        &self,
        trip_id: &str,
        include_backup_ideas: bool,
        after_canvas_read: F,
    ) -> Result<String, VaultError>
    where
        F: FnOnce(),
    {
        let snapshot = self.load_full_trip_snapshot_after_canvas_read(trip_id, after_canvas_read)?;
        Ok(render_itinerary_html(
            self.vault_root(),
            &snapshot,
            include_backup_ideas,
        ))
    }
}

pub fn itinerary_filename_slug(trip_title: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in trip_title.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        "trip".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn default_itinerary_export_path(trip_title: &str) -> Result<PathBuf, VaultError> {
    let downloads_dir = dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Downloads")))
        .ok_or_else(|| VaultError::Internal("Could not resolve Downloads directory".into()))?;
    let slug = itinerary_filename_slug(trip_title);
    Ok(downloads_dir.join(format!("{slug}-itinerary.html")))
}

fn validate_itinerary_export_path(vault_root: &Path, target_path: &Path) -> Result<(), VaultError> {
    if let Ok(meta) = fs::symlink_metadata(target_path) {
        if meta.file_type().is_symlink() {
            return Err(VaultError::Validation(format!(
                "output_path cannot be a symlink: {}",
                target_path.display()
            )));
        }
        if meta.is_dir() {
            return Err(VaultError::Validation(format!(
                "output_path must be a file path, not a directory: {}",
                target_path.display()
            )));
        }
    }

    let ext = target_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    if !matches!(ext.as_deref(), Some("html") | Some("htm")) {
        return Err(VaultError::Validation(format!(
            "output_path must have an .html or .htm extension: {}",
            target_path.display()
        )));
    }

    let resolved_target = normalize_path_for_boundary_check(target_path)?;
    let resolved_vault = normalize_path_for_boundary_check(vault_root)?;
    if resolved_target == resolved_vault || resolved_target.starts_with(&resolved_vault) {
        return Err(VaultError::Validation(format!(
            "output_path cannot be inside the Vault directory: {}",
            target_path.display()
        )));
    }

    Ok(())
}

fn normalize_path_for_boundary_check(path: &Path) -> Result<PathBuf, VaultError> {
    let absolute = absolutize_path(path.to_path_buf())?;
    let mut lexical = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                lexical.pop();
            }
            other => lexical.push(other.as_os_str()),
        }
    }

    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    let mut cursor = lexical.as_path();
    loop {
        if cursor.exists() {
            let mut canonical = fs::canonicalize(cursor)?;
            for part in suffix.into_iter().rev() {
                canonical.push(part);
            }
            return Ok(canonical);
        }
        match cursor.file_name() {
            Some(name) => {
                suffix.push(name.to_os_string());
                match cursor.parent() {
                    Some(parent) => cursor = parent,
                    None => return Ok(lexical),
                }
            }
            None => return Ok(lexical),
        }
    }
}

fn write_file_atomically(parent: &Path, target_path: &Path, bytes: &[u8]) -> Result<(), VaultError> {
    let tmp_path = parent.join(format!(".trip-planner-export-{}.tmp", Uuid::new_v4()));
    let write_res = (|| -> Result<(), VaultError> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Ok(meta) = fs::symlink_metadata(target_path) {
        if meta.file_type().is_symlink() {
            let _ = fs::remove_file(&tmp_path);
            return Err(VaultError::Validation(format!(
                "output_path cannot be a symlink: {}",
                target_path.display()
            )));
        }
    }

    if let Err(err) = fs::rename(&tmp_path, target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(VaultError::Io(err));
    }

    Ok(())
}

fn render_itinerary_html(
    vault_root: &Path,
    snapshot: &FullTripSnapshot,
    include_backup_ideas: bool,
) -> String {
    let mut image_cache: HashMap<String, Option<String>> = HashMap::new();
    let trip = &snapshot.trip;
    let days = &snapshot.schedule_days;
    let cards = &snapshot.cards;
    let groups = &snapshot.groups;
    let categories_by_id: HashMap<&str, &Category> = snapshot
        .categories
        .iter()
        .map(|cat| (cat.id.as_str(), cat))
        .collect();
    let mut out = String::with_capacity(8192);
    let title_esc = escape_html(&trip.title);

    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n");
    out.push_str("<meta charset=\"UTF-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n");
    out.push_str(&format!("<title>{title_esc} — Itinerary</title>\n"));
    out.push_str("<style>\n");
    out.push_str(ITINERARY_CSS);
    out.push_str("</style>\n</head>\n<body>\n");
    out.push_str("<main class=\"itinerary\">\n");
    out.push_str("<header class=\"trip-header\">\n");
    out.push_str(&format!("<h1>{title_esc}</h1>\n"));
    out.push_str(&format!(
        "<p class=\"trip-meta\">{} {}</p>\n",
        days.len(),
        if days.len() == 1 { "day" } else { "days" }
    ));
    out.push_str("</header>\n");

    for (idx, day) in days.iter().enumerate() {
        let day_label = format_day_label(idx, trip.start_date.as_deref());
        out.push_str("<section class=\"day-block\">\n");
        out.push_str(&format!("<h2 class=\"day-title\">{}</h2>\n", escape_html(&day_label)));

        let non_empty_sections: Vec<_> = day
            .sections
            .iter()
            .filter(|s| !s.entries.is_empty())
            .collect();

        if non_empty_sections.is_empty() {
            out.push_str("<p class=\"empty-day\">No scheduled items for this day.</p>\n");
        } else {
            for section in non_empty_sections {
                out.push_str("<div class=\"section-block\">\n");
                out.push_str(&format!(
                    "<h3 class=\"section-title\">{}</h3>\n",
                    escape_html(&section.name)
                ));
                out.push_str("<div class=\"entries-list\">\n");
                for entry in &section.entries {
                    render_entry(
                        &mut out,
                        vault_root,
                        entry,
                        &categories_by_id,
                        &mut image_cache,
                    );
                }
                out.push_str("</div>\n</div>\n");
            }
        }
        out.push_str("</section>\n");
    }

    if include_backup_ideas {
        render_backup_ideas_appendix(
            &mut out,
            vault_root,
            days,
            cards,
            groups,
            &categories_by_id,
            &mut image_cache,
        );
    }

    out.push_str("</main>\n</body>\n</html>\n");
    out
}

fn render_backup_ideas_appendix(
    out: &mut String,
    vault_root: &Path,
    days: &[ScheduleDay],
    cards: &[Card],
    groups: &[Group],
    categories_by_id: &HashMap<&str, &Category>,
    image_cache: &mut HashMap<String, Option<String>>,
) {
    let scheduled_ids: HashSet<&str> = days
        .iter()
        .flat_map(|d| d.sections.iter())
        .flat_map(|s| s.entries.iter())
        .filter_map(|e| e.card_id.as_deref())
        .collect();

    let unscheduled: Vec<&Card> = cards
        .iter()
        .filter(|c| !scheduled_ids.contains(c.id.as_str()))
        .collect();

    if unscheduled.is_empty() {
        return;
    }

    let mut cards_by_group: HashMap<Option<&str>, Vec<&Card>> = HashMap::new();
    for card in unscheduled {
        cards_by_group
            .entry(card.group_id.as_deref())
            .or_default()
            .push(card);
    }
    for list in cards_by_group.values_mut() {
        list.sort_by_key(|c| c.sort_order);
    }

    let mut children_by_parent: HashMap<Option<&str>, Vec<&Group>> = HashMap::new();
    for group in groups {
        children_by_parent
            .entry(group.parent_group_id.as_deref())
            .or_default()
            .push(group);
    }
    for list in children_by_parent.values_mut() {
        list.sort_by_key(|g| g.sort_order);
    }

    out.push_str("<section class=\"appendix-block\">\n");
    out.push_str("<h2 class=\"appendix-title\">Backup Ideas (Unscheduled)</h2>\n");

    if let Some(root_groups) = children_by_parent.get(&None) {
        for group in root_groups {
            render_group_subtree(
                out,
                vault_root,
                group,
                3,
                &children_by_parent,
                &cards_by_group,
                categories_by_id,
                image_cache,
            );
        }
    }

    if let Some(ungrouped) = cards_by_group.get(&None) {
        out.push_str("<div class=\"group-section\">\n");
        out.push_str("<h3 class=\"group-heading\">Ungrouped</h3>\n");
        out.push_str("<div class=\"entries-list\">\n");
        for card in ungrouped {
            render_backup_card(out, vault_root, card, categories_by_id, image_cache);
        }
        out.push_str("</div>\n</div>\n");
    }

    out.push_str("</section>\n");
}

fn has_unscheduled_in_subtree(
    group_id: &str,
    children_by_parent: &HashMap<Option<&str>, Vec<&Group>>,
    cards_by_group: &HashMap<Option<&str>, Vec<&Card>>,
) -> bool {
    if cards_by_group
        .get(&Some(group_id))
        .is_some_and(|v| !v.is_empty())
    {
        return true;
    }
    children_by_parent
        .get(&Some(group_id))
        .is_some_and(|children| {
            children.iter().any(|child| {
                has_unscheduled_in_subtree(&child.id, children_by_parent, cards_by_group)
            })
        })
}

#[allow(clippy::too_many_arguments)]
fn render_group_subtree(
    out: &mut String,
    vault_root: &Path,
    group: &Group,
    heading_level: u8,
    children_by_parent: &HashMap<Option<&str>, Vec<&Group>>,
    cards_by_group: &HashMap<Option<&str>, Vec<&Card>>,
    categories_by_id: &HashMap<&str, &Category>,
    image_cache: &mut HashMap<String, Option<String>>,
) {
    if !has_unscheduled_in_subtree(&group.id, children_by_parent, cards_by_group) {
        return;
    }

    let level = heading_level.min(6);
    out.push_str("<div class=\"group-section\">\n");
    out.push_str(&format!(
        "<h{level} class=\"group-heading\">{}</h{level}>\n",
        escape_html(&group.title)
    ));

    if let Some(group_cards) = cards_by_group.get(&Some(group.id.as_str())) {
        out.push_str("<div class=\"entries-list\">\n");
        for card in group_cards {
            render_backup_card(out, vault_root, card, categories_by_id, image_cache);
        }
        out.push_str("</div>\n");
    }

    if let Some(children) = children_by_parent.get(&Some(group.id.as_str())) {
        for child in children {
            render_group_subtree(
                out,
                vault_root,
                child,
                heading_level + 1,
                children_by_parent,
                cards_by_group,
                categories_by_id,
                image_cache,
            );
        }
    }

    out.push_str("</div>\n");
}

fn render_backup_card(
    out: &mut String,
    vault_root: &Path,
    card: &Card,
    categories_by_id: &HashMap<&str, &Category>,
    image_cache: &mut HashMap<String, Option<String>>,
) {
    let title = card_display_title(card);
    let card_notes = card.notes.as_deref().filter(|s| !s.trim().is_empty());
    let category = card
        .category_id
        .as_deref()
        .and_then(|cid| categories_by_id.get(cid).copied());
    render_item_card(
        out,
        vault_root,
        title,
        category,
        card_notes,
        None,
        card.source_url.as_deref(),
        card.image_path.as_deref(),
        image_cache,
    );
}

fn render_entry(
    out: &mut String,
    vault_root: &Path,
    entry: &ScheduleEntry,
    categories_by_id: &HashMap<&str, &Category>,
    image_cache: &mut HashMap<String, Option<String>>,
) {
    let card = entry.linked_card.as_ref();
    let title = schedule_entry_display_title(entry);
    let category = card
        .and_then(|c| c.category_id.as_deref())
        .and_then(|cid| categories_by_id.get(cid).copied());
    let card_notes = card.and_then(|c| c.notes.as_deref()).filter(|s| !s.trim().is_empty());
    let entry_notes = entry.notes.as_deref().filter(|s| !s.trim().is_empty());
    let source_url = card.and_then(|c| c.source_url.as_deref());
    let image_path = card.and_then(|c| c.image_path.as_deref());

    render_item_card(
        out,
        vault_root,
        title,
        category,
        card_notes,
        entry_notes,
        source_url,
        image_path,
        image_cache,
    );
}

fn category_color_class(color: &str) -> &'static str {
    match color.trim().to_ascii_lowercase().as_str() {
        "sky" => "cat-sky",
        "mint" => "cat-mint",
        "lavender" => "cat-lavender",
        "peach" => "cat-peach",
        "rose" => "cat-rose",
        "lemon" => "cat-lemon",
        "sand" => "cat-sand",
        _ => "cat-sky",
    }
}

#[allow(clippy::too_many_arguments)]
fn render_item_card(
    out: &mut String,
    vault_root: &Path,
    title: &str,
    category: Option<&Category>,
    card_notes: Option<&str>,
    entry_notes: Option<&str>,
    source_url: Option<&str>,
    image_path: Option<&str>,
    image_cache: &mut HashMap<String, Option<String>>,
) {
    out.push_str("<article class=\"entry-card\">\n");

    if let Some(rel_path) = image_path {
        if let Some(data_uri) = load_downscaled_jpeg_data_uri(vault_root, rel_path, image_cache) {
            out.push_str(&format!(
                "<img class=\"entry-thumb\" src=\"{data_uri}\" alt=\"{}\">\n",
                escape_html(title)
            ));
        }
    }

    out.push_str("<div class=\"entry-body\">\n");
    out.push_str("<div class=\"entry-header\">\n");
    out.push_str(&format!("<h4 class=\"entry-title\">{}</h4>\n", escape_html(title)));
    if let Some(cat) = category {
        let color_class = category_color_class(&cat.color);
        out.push_str(&format!(
            "<span class=\"category-pill {color_class}\"><span class=\"category-dot\" aria-hidden=\"true\"></span>{}</span>\n",
            escape_html(&cat.name)
        ));
    }
    out.push_str("</div>\n");

    if let Some(notes) = card_notes {
        out.push_str(&format!(
            "<p class=\"card-notes\">{}</p>\n",
            escape_html_with_breaks(notes)
        ));
    }

    if let Some(notes) = entry_notes {
        let class_name = if card_notes.is_some() {
            "entry-note-badge"
        } else {
            "entry-notes"
        };
        out.push_str(&format!(
            "<p class=\"{class_name}\">{}</p>\n",
            escape_html_with_breaks(notes)
        ));
    }

    if let Some(url) = source_url.and_then(sanitize_http_url) {
        let esc = escape_html(url);
        out.push_str(&format!(
            "<a class=\"entry-link\" href=\"{esc}\" target=\"_blank\" rel=\"noopener noreferrer\">{esc}</a>\n"
        ));
    }

    out.push_str("</div>\n</article>\n");
}

fn sanitize_http_url(raw: &str) -> Option<&str> {
    let trimmed = raw.trim();
    if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
        Some(trimmed)
    } else {
        None
    }
}

fn load_downscaled_jpeg_data_uri(
    vault_root: &Path,
    rel_path: &str,
    cache: &mut HashMap<String, Option<String>>,
) -> Option<String> {
    if let Some(cached) = cache.get(rel_path) {
        return cached.clone();
    }

    let full_path = resolve_vault_asset_path(vault_root, rel_path).ok()?;
    let result = encode_downscaled_jpeg_data_uri(&full_path);
    cache.insert(rel_path.to_string(), result.clone());
    result
}

fn encode_downscaled_jpeg_data_uri(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let img = decode_image_with_limits(&bytes, None).ok()?;
    let resized = if img.width() > MAX_EXPORT_IMAGE_WIDTH {
        let new_height = ((img.height() as f64)
            * (MAX_EXPORT_IMAGE_WIDTH as f64 / img.width() as f64))
            .round()
            .max(1.0) as u32;
        img.resize_exact(MAX_EXPORT_IMAGE_WIDTH, new_height, FilterType::Triangle)
    } else {
        img
    };

    let rgb = resized.to_rgb8();
    let mut jpeg_buf = Vec::new();
    let mut encoder = JpegEncoder::new_with_quality(&mut jpeg_buf, EXPORT_JPEG_QUALITY);
    encoder.encode_image(&rgb).ok()?;

    Some(format!(
        "data:image/jpeg;base64,{}",
        BASE64.encode(&jpeg_buf)
    ))
}

fn format_day_label(day_index: usize, start_date: Option<&str>) -> String {
    let day_number = day_index + 1;
    let Some(raw) = start_date else {
        return format!("Day {day_number}");
    };
    let Ok(parsed) = NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d") else {
        return format!("Day {day_number}");
    };
    let date = parsed + Duration::days(day_index as i64);
    format!("Day {day_number} · {}", date.format("%a %b %-d"))
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_html_with_breaks(input: &str) -> String {
    escape_html(input).replace('\n', "<br>")
}

const ITINERARY_CSS: &str = r#"
:root {
  --bg: #f8fafc;
  --surface: #ffffff;
  --border: #e2e8f0;
  --text: #0f172a;
  --muted: #475569;
  --accent: #2563eb;
}
* { box-sizing: border-box; }
body {
  margin: 0;
  padding: 0;
  background: var(--bg);
  color: var(--text);
  font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", Roboto, sans-serif;
  line-height: 1.5;
  -webkit-font-smoothing: antialiased;
}
.itinerary {
  max-width: 780px;
  margin: 0 auto;
  padding: 24px 16px 48px;
}
.trip-header {
  border-bottom: 2px solid var(--border);
  padding-bottom: 16px;
  margin-bottom: 24px;
}
.trip-header h1 {
  margin: 0 0 4px;
  font-size: 1.75rem;
  line-height: 1.2;
}
.trip-meta {
  margin: 0;
  color: var(--muted);
  font-size: 0.9rem;
}
.day-block {
  margin-bottom: 28px;
}
.day-title {
  margin: 0 0 12px;
  font-size: 1.25rem;
  color: var(--text);
  border-left: 4px solid var(--accent);
  padding-left: 10px;
}
.empty-day {
  margin: 0;
  color: var(--muted);
  font-style: italic;
  font-size: 0.9rem;
}
.section-block {
  margin-bottom: 16px;
}
.section-title {
  margin: 0 0 8px;
  font-size: 0.85rem;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: var(--muted);
}
.entries-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.entry-card {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 12px;
  overflow: hidden;
  box-shadow: 0 1px 2px rgba(15, 23, 42, 0.04);
}
.entry-thumb {
  display: block;
  width: 100%;
  max-height: 360px;
  object-fit: cover;
  background: #f1f5f9;
}
.entry-body {
  padding: 12px 14px;
}
.entry-header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px 8px;
  margin-bottom: 4px;
}
.entry-title {
  margin: 0;
  font-size: 1rem;
  font-weight: 600;
}
.category-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 2px 8px;
  border-radius: 9999px;
  border: 1px solid transparent;
  font-size: 0.72rem;
  font-weight: 500;
  line-height: 1.3;
  white-space: nowrap;
  -webkit-print-color-adjust: exact;
  print-color-adjust: exact;
}
.category-dot {
  width: 6px;
  height: 6px;
  border-radius: 9999px;
  flex-shrink: 0;
  -webkit-print-color-adjust: exact;
  print-color-adjust: exact;
}
.category-pill.cat-sky { background: #f0f9ff; border-color: #bae6fd; color: #0c4a6e; }
.category-pill.cat-sky .category-dot { background: #0284c7; }
.category-pill.cat-mint { background: #ecfdf5; border-color: #a7f3d0; color: #064e3b; }
.category-pill.cat-mint .category-dot { background: #059669; }
.category-pill.cat-lavender { background: #f5f3ff; border-color: #ddd6fe; color: #4c1d95; }
.category-pill.cat-lavender .category-dot { background: #7c3aed; }
.category-pill.cat-peach { background: #fff7ed; border-color: #fed7aa; color: #7c2d12; }
.category-pill.cat-peach .category-dot { background: #ea580c; }
.category-pill.cat-rose { background: #fff1f2; border-color: #fecdd3; color: #881337; }
.category-pill.cat-rose .category-dot { background: #e11d48; }
.category-pill.cat-lemon { background: #fefce8; border-color: #fde68a; color: #713f12; }
.category-pill.cat-lemon .category-dot { background: #ca8a04; }
.category-pill.cat-sand { background: #fafaf9; border-color: #e7e5e4; color: #44403c; }
.category-pill.cat-sand .category-dot { background: #78716c; }
.entry-notes, .card-notes {
  margin: 4px 0 0;
  font-size: 0.9rem;
  color: var(--muted);
}
.entry-note-badge {
  margin: 6px 0 0;
  padding: 6px 10px;
  background: #eff6ff;
  border-left: 3px solid var(--accent);
  border-radius: 4px;
  font-size: 0.875rem;
  color: #1e3a8a;
}
.entry-link {
  display: inline-block;
  margin-top: 8px;
  font-size: 0.85rem;
  color: var(--accent);
  text-decoration: none;
  word-break: break-all;
}
.entry-link:hover { text-decoration: underline; }
.appendix-block {
  margin-top: 36px;
  padding-top: 24px;
  border-top: 2px solid var(--border);
}
.appendix-title {
  margin: 0 0 16px;
  font-size: 1.3rem;
}
.group-section {
  margin: 12px 0 16px;
  padding-left: 12px;
  border-left: 2px solid var(--border);
}
.group-heading {
  margin: 0 0 10px;
  font-size: 1rem;
  color: var(--text);
}
@media print {
  @page { margin: 14mm; }
  body { background: #ffffff; color: #000000; font-size: 11pt; }
  .itinerary { max-width: 100%; padding: 0; }
  .day-block { break-inside: avoid-page; }
  .section-block { break-inside: avoid-page; }
  .entry-card {
    break-inside: avoid;
    page-break-inside: avoid;
    box-shadow: none;
    border-color: #cbd5e1;
  }
  .category-pill {
    -webkit-print-color-adjust: exact;
    print-color-adjust: exact;
  }
  .appendix-block { break-before: page; }
  a.entry-link::after {
    content: " (" attr(href) ")";
    font-size: 8.5pt;
    color: #475569;
  }
}
"#;

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
    use image::{ImageFormat, Rgb, RgbImage};
    use rusqlite::{params, Connection};
    use tempfile::TempDir;

    use crate::vault::{
        CreateCardFromImageBytesInput, CreateCardInput, CreateCategoryInput, CreateGroupInput,
        CreateLinkedEntryInput, CreateStandaloneEntryInput, CreateTripInput, MoveCardInput,
        UpdateCardInput, UpdateGroupInput, UpdateTripInput, VaultError, VaultService,
    };

    #[test]
    fn export_itinerary_html_renders_days_dates_non_empty_sections_entries_and_print_css() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().to_path_buf()).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor Escape".to_string(),
                start_date: Some("2026-06-12".to_string()),
                day_count: Some(2),
            })
            .unwrap();

        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let day1_all_day = &days[0].sections[0];
        let day1_morning = service.create_section(&days[0].id, "Morning").unwrap();
        let _day1_empty = service.create_section(&days[0].id, "Empty Evening").unwrap();

        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: day1_all_day.id.clone(),
                title: "Ferry to Siquijor".to_string(),
                notes: Some("Bring passport & cash".to_string()),
            })
            .unwrap();

        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: day1_morning.id.clone(),
                title: "Cambugahay Falls".to_string(),
                notes: None,
            })
            .unwrap();

        let html = service.export_itinerary_html(&trip.id, false).unwrap();

        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("Siquijor Escape"));
        assert!(html.contains("Day 1 · Fri Jun 12"));
        assert!(html.contains("Day 2 · Sat Jun 13"));
        assert!(html.contains("Ferry to Siquijor"));
        assert!(html.contains("Bring passport &amp; cash"));
        assert!(html.contains("Morning"));
        assert!(html.contains("Cambugahay Falls"));
        assert!(!html.contains("Empty Evening"));
        assert!(html.contains("@media print"));
        assert!(!html.contains("<link"));
        assert!(!html.contains("<script src="));
        let day1_pos = html.find("Day 1 · Fri Jun 12").unwrap();
        let day2_pos = html.find("Day 2 · Sat Jun 13").unwrap();
        assert!(day1_pos < day2_pos);
        let ferry_pos = html.find("Ferry to Siquijor").unwrap();
        let falls_pos = html.find("Cambugahay Falls").unwrap();
        assert!(ferry_pos < falls_pos);
    }

    #[test]
    fn export_itinerary_html_embeds_downscaled_jpeg_base64_notes_and_escaped_urls() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().to_path_buf()).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Island Hop".to_string(),
                start_date: None,
                day_count: Some(1),
            })
            .unwrap();

        // Create a 1200x600 PNG in memory
        let img = RgbImage::from_pixel(1200, 600, Rgb([24, 119, 242]));
        let mut png_bytes = Vec::new();
        img.write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
            .unwrap();

        let card = service
            .create_card_from_image_bytes(CreateCardFromImageBytesInput {
                trip_id: trip.id.clone(),
                bytes: png_bytes.clone(),
                extension: "png".to_string(),
                pos_x: 0.0,
                pos_y: 0.0,
                title: Some("Coco Grove Resort".to_string()),
            })
            .unwrap();

        let card = service
            .update_card(UpdateCardInput {
                id: card.id.clone(),
                title: Some("Coco Grove Resort".to_string()),
                notes: Some("Beachfront cottages".to_string()),
                source_url: Some("https://example.com/place?a=1&b=2".to_string()),
                category_id: None,
            })
            .unwrap();

        let unsafe_card = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Sketchy Link".to_string()),
                notes: None,
                source_url: Some("javascript:alert(1)".to_string()),
                pos_x: 100.0,
                pos_y: 0.0,
                category_id: None,
            })
            .unwrap();

        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let section_id = days[0].sections[0].id.clone();

        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: section_id.clone(),
                card_id: card.id.clone(),
                notes: Some("Check in at 2pm".to_string()),
            })
            .unwrap();

        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id,
                card_id: unsafe_card.id.clone(),
                notes: None,
            })
            .unwrap();

        let html = service.export_itinerary_html(&trip.id, false).unwrap();

        // Verify notes and escaped clickable URL
        assert!(html.contains("Coco Grove Resort"));
        assert!(html.contains("Beachfront cottages"));
        assert!(html.contains("Check in at 2pm"));
        assert!(html.contains(r#"href="https://example.com/place?a=1&amp;b=2""#));
        assert!(!html.contains("javascript:alert(1)"));

        // Verify downscaled JPEG base64 thumbnail (max 800px wide => 800x400)
        let prefix = "data:image/jpeg;base64,";
        let start = html.find(prefix).expect("expected base64 JPEG data URI");
        let after = &html[start + prefix.len()..];
        let end = after.find('"').unwrap();
        let b64 = &after[..end];
        let decoded = BASE64.decode(b64).unwrap();
        let exported_img = image::load_from_memory(&decoded).unwrap();
        assert_eq!(exported_img.width(), 800);
        assert_eq!(exported_img.height(), 400);

        // Verify original Vault image is untouched
        let orig_rel = card.image_path.as_ref().unwrap();
        let orig_bytes = std::fs::read(service.vault_root().join(orig_rel)).unwrap();
        assert_eq!(orig_bytes, png_bytes);
    }

    #[test]
    fn export_itinerary_html_backup_ideas_appendix_toggles_and_mirrors_group_hierarchy() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().to_path_buf()).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Siquijor Plan".to_string(),
                start_date: None,
                day_count: Some(1),
            })
            .unwrap();

        let siquijor = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: None,
                title: "Siquijor".to_string(),
                color: Some("sage".to_string()),
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .unwrap();
        let restaurants = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: Some(siquijor.id.clone()),
                title: "Restaurants".to_string(),
                color: Some("peach".to_string()),
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .unwrap();
        let scheduled_only = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: Some(siquijor.id.clone()),
                title: "Scheduled Only".to_string(),
                color: Some("sky".to_string()),
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .unwrap();
        let _empty_group = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: None,
                title: "Empty Group".to_string(),
                color: Some("sand".to_string()),
                pos_x: 300.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .unwrap();

        let baha_bar = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Baha Bar".to_string()),
                notes: Some("Live music".to_string()),
                source_url: None,
                pos_x: 0.0,
                pos_y: 0.0,
                category_id: None,
            })
            .unwrap();
        service
            .move_card(MoveCardInput {
                card_id: baha_bar.id.clone(),
                target_group_id: Some(restaurants.id.clone()),
                target_index: Some(0),
                pos_x: None,
                pos_y: None,
            })
            .unwrap();

        let coco_grove = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Coco Grove".to_string()),
                notes: None,
                source_url: None,
                pos_x: 0.0,
                pos_y: 0.0,
                category_id: None,
            })
            .unwrap();
        service
            .move_card(MoveCardInput {
                card_id: coco_grove.id.clone(),
                target_group_id: Some(scheduled_only.id.clone()),
                target_index: Some(0),
                pos_x: None,
                pos_y: None,
            })
            .unwrap();

        let _backup_ferry = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Backup Ferry".to_string()),
                notes: None,
                source_url: None,
                pos_x: 500.0,
                pos_y: 0.0,
                category_id: None,
            })
            .unwrap();

        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: days[0].sections[0].id.clone(),
                card_id: coco_grove.id.clone(),
                notes: None,
            })
            .unwrap();

        let html_off = service.export_itinerary_html(&trip.id, false).unwrap();
        assert!(!html_off.contains("Backup Ideas"));
        assert!(!html_off.contains("Baha Bar"));
        assert!(!html_off.contains("Backup Ferry"));

        let html_on = service.export_itinerary_html(&trip.id, true).unwrap();
        assert!(html_on.contains("Backup Ideas"));
        let appendix_start = html_on.find("Backup Ideas").unwrap();
        let appendix_html = &html_on[appendix_start..];
        assert!(appendix_html.contains("Siquijor"));
        assert!(appendix_html.contains("Restaurants"));
        assert!(appendix_html.contains("Baha Bar"));
        assert!(appendix_html.contains("Ungrouped"));
        assert!(appendix_html.contains("Backup Ferry"));
        assert!(!appendix_html.contains("Scheduled Only"));
        assert!(!appendix_html.contains("Empty Group"));
        assert!(!appendix_html.contains("Coco Grove"));

        // Nested hierarchy order: Siquijor heading precedes Restaurants heading precedes Baha Bar
        let siq_pos = appendix_html.find("Siquijor").unwrap();
        let rest_pos = appendix_html.find("Restaurants").unwrap();
        let baha_pos = appendix_html.find("Baha Bar").unwrap();
        assert!(siq_pos < rest_pos && rest_pos < baha_pos);
    }

    #[test]
    fn export_itinerary_html_returns_standard_not_found_error_for_missing_trip() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().to_path_buf()).unwrap();

        for include_backup_ideas in [false, true] {
            let err = service
                .export_itinerary_html("missing-trip", include_backup_ideas)
                .expect_err("missing trip should fail");
            assert!(
                matches!(err, VaultError::NotFound(ref msg) if msg == "Trip missing-trip not found"),
                "expected VaultError::NotFound(\"Trip missing-trip not found\"), got {err:?}"
            );
        }
    }

    #[test]
    fn export_itinerary_html_uses_unified_card_display_titles_and_standalone_entry_fallbacks() {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");
        let service = VaultService::open(vault_root.clone()).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Unified Titles".to_string(),
                start_date: None,
                day_count: Some(1),
            })
            .unwrap();
        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let section_id = days[0].sections[0].id.clone();

        // Helper to create 5 card variants (titled, url-only, whitespace+url, whitespace-only, photo-only)
        let img = RgbImage::from_pixel(16, 16, Rgb([10, 20, 30]));
        let mut png_bytes = Vec::new();
        img.write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
            .unwrap();

        let make_card_variants = |prefix: &str| {
            let titled = service
                .create_card(CreateCardInput {
                    trip_id: trip.id.clone(),
                    title: Some(format!("  {prefix} Titled  ")),
                    notes: None,
                    source_url: Some(format!("https://example.com/{prefix}-titled")),
                    category_id: None,
                    pos_x: 0.0,
                    pos_y: 0.0,
                })
                .unwrap();
            let url_only = service
                .create_card(CreateCardInput {
                    trip_id: trip.id.clone(),
                    title: None,
                    notes: None,
                    source_url: Some(format!("https://example.com/{prefix}-url-only")),
                    category_id: None,
                    pos_x: 10.0,
                    pos_y: 0.0,
                })
                .unwrap();
            let whitespace_with_url = service
                .create_card(CreateCardInput {
                    trip_id: trip.id.clone(),
                    title: Some("Placeholder".to_string()),
                    notes: None,
                    source_url: Some(format!("https://example.com/{prefix}-ws-url")),
                    category_id: None,
                    pos_x: 20.0,
                    pos_y: 0.0,
                })
                .unwrap();
            let whitespace_without_url = service
                .create_card(CreateCardInput {
                    trip_id: trip.id.clone(),
                    title: Some("Placeholder 2".to_string()),
                    notes: None,
                    source_url: Some("https://example.com/ignored".to_string()),
                    pos_x: 30.0,
                    pos_y: 0.0,
                    category_id: None,
                })
                .unwrap();
            let photo_only = service
                .create_card_from_image_bytes(CreateCardFromImageBytesInput {
                    trip_id: trip.id.clone(),
                    bytes: png_bytes.clone(),
                    extension: "png".to_string(),
                    pos_x: 40.0,
                    pos_y: 0.0,
                    title: None,
                })
                .unwrap();

            {
                let conn = Connection::open(vault_root.join("trip_planner.db")).unwrap();
                conn.execute(
                    "UPDATE cards SET title = '   \t ', source_url = ?2 WHERE id = ?1",
                    params![
                        whitespace_with_url.id,
                        format!("  https://example.com/{prefix}-ws-url  ")
                    ],
                )
                .unwrap();
                conn.execute(
                    "UPDATE cards SET title = '   ', source_url = '  \n  ' WHERE id = ?1",
                    params![whitespace_without_url.id],
                )
                .unwrap();
            }

            (
                titled,
                url_only,
                whitespace_with_url,
                whitespace_without_url,
                photo_only,
            )
        };

        // Scheduled linked cards
        let (
            sched_titled,
            sched_url_only,
            sched_ws_url,
            sched_ws_no_url,
            sched_photo_only,
        ) = make_card_variants("sched");

        for card in [
            &sched_titled,
            &sched_url_only,
            &sched_ws_url,
            &sched_ws_no_url,
            &sched_photo_only,
        ] {
            service
                .create_linked_entry(CreateLinkedEntryInput {
                    section_id: section_id.clone(),
                    card_id: card.id.clone(),
                    notes: None,
                })
                .unwrap();
        }

        // Unscheduled backup cards
        let _backup_variants = make_card_variants("backup");

        // Standalone schedule entries: titled, whitespace-titled, and empty/NULL
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: section_id.clone(),
                title: "  Airport Transfer  ".to_string(),
                notes: None,
            })
            .unwrap();
        let standalone_ws = service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: section_id.clone(),
                title: "Placeholder WS".to_string(),
                notes: None,
            })
            .unwrap();
        let standalone_empty = service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: section_id.clone(),
                title: "Placeholder Empty".to_string(),
                notes: None,
            })
            .unwrap();
        {
            let conn = Connection::open(vault_root.join("trip_planner.db")).unwrap();
            conn.execute(
                "UPDATE schedule_entries SET title = '   \t  ' WHERE id = ?1",
                params![standalone_ws.id],
            )
            .unwrap();
            conn.execute(
                "UPDATE schedule_entries SET title = NULL WHERE id = ?1",
                params![standalone_empty.id],
            )
            .unwrap();
        }

        let html = service.export_itinerary_html(&trip.id, true).unwrap();
        let appendix_start = html
            .find("Backup Ideas (Unscheduled)")
            .expect("expected appendix");
        let schedule_html = &html[..appendix_start];
        let appendix_html = &html[appendix_start..];

        let extract_titles = |fragment: &str| -> Vec<String> {
            let marker = "<h4 class=\"entry-title\">";
            fragment
                .split(marker)
                .skip(1)
                .map(|part| {
                    let end = part.find("</h4>").expect("closing h4");
                    part[..end].to_string()
                })
                .collect()
        };

        assert_eq!(
            extract_titles(schedule_html),
            vec![
                "sched Titled",
                "https://example.com/sched-url-only",
                "https://example.com/sched-ws-url",
                "Untitled Card",
                "Untitled Card",
                "Airport Transfer",
                "Untitled",
                "Untitled",
            ]
        );

        assert_eq!(
            extract_titles(appendix_html),
            vec![
                "backup Titled",
                "https://example.com/backup-url-only",
                "https://example.com/backup-ws-url",
                "Untitled Card",
                "Untitled Card",
            ]
        );
    }

    #[test]
    fn export_itinerary_html_keeps_trip_schedule_and_unscheduled_cards_consistent_during_concurrent_write()
    {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");
        let reader = VaultService::open(vault_root.clone()).unwrap();
        let writer = VaultService::open(vault_root).unwrap();

        let trip = reader
            .create_trip(CreateTripInput {
                title: "Original Trip".to_string(),
                start_date: Some("2026-08-01".to_string()),
                day_count: Some(1),
            })
            .unwrap();
        let group = reader
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: None,
                title: "Original Group".to_string(),
                color: Some("sage".to_string()),
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .unwrap();
        let scheduled_card = reader
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Original Scheduled Card".to_string()),
                notes: None,
                source_url: None,
                pos_x: 0.0,
                pos_y: 0.0,
                category_id: None,
            })
            .unwrap();
        let backup_card = reader
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Original Backup Card".to_string()),
                notes: None,
                source_url: None,
                pos_x: 100.0,
                pos_y: 0.0,
                category_id: None,
            })
            .unwrap();
        reader
            .move_card(MoveCardInput {
                card_id: backup_card.id.clone(),
                target_group_id: Some(group.id.clone()),
                target_index: Some(0),
                pos_x: None,
                pos_y: None,
            })
            .unwrap();
        let section_id = reader.get_trip_schedule_days(&trip.id).unwrap()[0].sections[0]
            .id
            .clone();
        reader
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: section_id.clone(),
                card_id: scheduled_card.id.clone(),
                notes: None,
            })
            .unwrap();

        let html = reader
            .export_itinerary_html_after_canvas_read(&trip.id, true, || {
                writer
                    .update_trip(UpdateTripInput {
                        id: trip.id.clone(),
                        title: "Updated Trip".to_string(),
                        start_date: Some("2026-09-15".to_string()),
                        day_count: None,
                        trim_mode: None,
                    })
                    .unwrap();
                writer
                    .update_card(UpdateCardInput {
                        id: scheduled_card.id.clone(),
                        title: Some("Updated Scheduled Card".to_string()),
                        notes: None,
                        source_url: None,
                        category_id: None,
                    })
                    .unwrap();
                writer
                    .update_card(UpdateCardInput {
                        id: backup_card.id.clone(),
                        title: Some("Updated Backup Card".to_string()),
                        notes: None,
                        source_url: None,
                        category_id: None,
                    })
                    .unwrap();
                writer
                    .update_group(UpdateGroupInput {
                        id: group.id.clone(),
                        title: "Updated Group".to_string(),
                        color: "sage".to_string(),
                    })
                    .unwrap();
                writer
                    .create_standalone_entry(CreateStandaloneEntryInput {
                        section_id: section_id.clone(),
                        title: "Concurrent Entry".to_string(),
                        notes: None,
                    })
                    .unwrap();
            })
            .unwrap();

        // Snapshot during concurrent write sees a single consistent pre-write view
        assert!(html.contains("Original Trip"));
        assert!(html.contains("Day 1 · Sat Aug 1"));
        assert!(html.contains("Original Scheduled Card"));
        assert!(html.contains("Original Group"));
        assert!(html.contains("Original Backup Card"));
        assert!(!html.contains("Updated Trip"));
        assert!(!html.contains("Sep 15"));
        assert!(!html.contains("Updated Scheduled Card"));
        assert!(!html.contains("Updated Group"));
        assert!(!html.contains("Updated Backup Card"));
        assert!(!html.contains("Concurrent Entry"));

        // Subsequent export sees the committed updates
        let updated_html = reader.export_itinerary_html(&trip.id, true).unwrap();
        assert!(updated_html.contains("Updated Trip"));
        assert!(updated_html.contains("Day 1 · Tue Sep 15"));
        assert!(updated_html.contains("Updated Scheduled Card"));
        assert!(updated_html.contains("Updated Group"));
        assert!(updated_html.contains("Updated Backup Card"));
        assert!(updated_html.contains("Concurrent Entry"));
    }

    #[test]
    fn export_itinerary_html_uses_constant_query_count_regardless_of_days_and_sections() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().to_path_buf()).unwrap();

        // Small Trip: 1 day, 1 section, 1 group, 1 scheduled card, 1 backup card
        let small_trip = service
            .create_trip(CreateTripInput {
                title: "Small Export Trip".to_string(),
                start_date: Some("2026-06-01".to_string()),
                day_count: Some(1),
            })
            .unwrap();
        let small_group = service
            .create_group(CreateGroupInput {
                trip_id: small_trip.id.clone(),
                parent_group_id: None,
                title: "Small Group".to_string(),
                color: Some("sage".to_string()),
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .unwrap();
        let small_card = service
            .create_card(CreateCardInput {
                trip_id: small_trip.id.clone(),
                title: Some("Small Scheduled".to_string()),
                notes: None,
                source_url: None,
                pos_x: 0.0,
                pos_y: 0.0,
                category_id: None,
            })
            .unwrap();
        let small_backup = service
            .create_card(CreateCardInput {
                trip_id: small_trip.id.clone(),
                title: Some("Small Backup".to_string()),
                notes: None,
                source_url: None,
                pos_x: 100.0,
                pos_y: 0.0,
                category_id: None,
            })
            .unwrap();
        service
            .move_card(MoveCardInput {
                card_id: small_backup.id.clone(),
                target_group_id: Some(small_group.id.clone()),
                target_index: Some(0),
                pos_x: None,
                pos_y: None,
            })
            .unwrap();
        let small_days = service.get_trip_schedule_days(&small_trip.id).unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: small_days[0].sections[0].id.clone(),
                card_id: small_card.id.clone(),
                notes: None,
            })
            .unwrap();

        // Large Trip: 5 days, 3 sections/day, 3 groups, reused card across all days + standalone entries + backups
        let large_trip = service
            .create_trip(CreateTripInput {
                title: "Large Export Trip".to_string(),
                start_date: Some("2026-07-01".to_string()),
                day_count: Some(5),
            })
            .unwrap();
        let mut large_groups = Vec::new();
        for idx in 0..3 {
            large_groups.push(
                service
                    .create_group(CreateGroupInput {
                        trip_id: large_trip.id.clone(),
                        parent_group_id: None,
                        title: format!("Large Group {idx}"),
                        color: Some("sky".to_string()),
                        pos_x: (idx as f64) * 200.0,
                        pos_y: 0.0,
                        wrap_width: None,
                    })
                    .unwrap(),
            );
        }
        let reused_card = service
            .create_card(CreateCardInput {
                trip_id: large_trip.id.clone(),
                title: Some("Reused Resort".to_string()),
                notes: None,
                source_url: None,
                pos_x: 0.0,
                pos_y: 0.0,
                category_id: None,
            })
            .unwrap();
        for (idx, group) in large_groups.iter().enumerate() {
            let backup = service
                .create_card(CreateCardInput {
                    trip_id: large_trip.id.clone(),
                    title: Some(format!("Backup Idea {idx}")),
                    notes: None,
                    source_url: None,
                    category_id: None,
                    pos_x: (idx as f64) * 50.0,
                    pos_y: 100.0,
                })
                .unwrap();
            service
                .move_card(MoveCardInput {
                    card_id: backup.id,
                    target_group_id: Some(group.id.clone()),
                    target_index: Some(0),
                    pos_x: None,
                    pos_y: None,
                })
                .unwrap();
        }
        let large_days = service.get_trip_schedule_days(&large_trip.id).unwrap();
        for (day_idx, day) in large_days.iter().enumerate() {
            let morning = service.create_section(&day.id, "Morning").unwrap();
            let evening = service.create_section(&day.id, "Evening").unwrap();
            service
                .create_linked_entry(CreateLinkedEntryInput {
                    section_id: day.sections[0].id.clone(),
                    card_id: reused_card.id.clone(),
                    notes: None,
                })
                .unwrap();
            service
                .create_standalone_entry(CreateStandaloneEntryInput {
                    section_id: morning.id,
                    title: format!("Morning Plan {}", day_idx + 1),
                    notes: None,
                })
                .unwrap();
            service
                .create_linked_entry(CreateLinkedEntryInput {
                    section_id: evening.id,
                    card_id: reused_card.id.clone(),
                    notes: None,
                })
                .unwrap();
        }

        let (small_q_off, small_html_off) = service
            .count_sql_statements(|| service.export_itinerary_html(&small_trip.id, false).unwrap());
        let (large_q_off, large_html_off) = service
            .count_sql_statements(|| service.export_itinerary_html(&large_trip.id, false).unwrap());
        let (small_q_on, small_html_on) = service
            .count_sql_statements(|| service.export_itinerary_html(&small_trip.id, true).unwrap());
        let (large_q_on, large_html_on) = service
            .count_sql_statements(|| service.export_itinerary_html(&large_trip.id, true).unwrap());

        assert!(small_html_off.contains("Small Scheduled"));
        assert!(!small_html_off.contains("Small Backup"));
        assert!(small_html_on.contains("Small Backup"));
        assert!(large_html_off.contains("Morning Plan 5"));
        assert!(large_html_on.contains("Backup Idea 2"));

        assert_eq!(
            large_q_off, small_q_off,
            "export_itinerary_html(false) query count should stay O(1) as days/sections grow (small={small_q_off}, large={large_q_off})"
        );
        assert_eq!(
            large_q_on, small_q_on,
            "export_itinerary_html(true) query count should stay O(1) as days/sections grow (small={small_q_on}, large={large_q_on})"
        );
        assert_eq!(
            small_q_off, small_q_on,
            "export_itinerary_html should use the same single atomic snapshot path regardless of include_backup_ideas"
        );
    }

    #[test]
    fn export_itinerary_html_to_file_enforces_extension_vault_boundary_symlink_and_atomic_write() {
        let tmp = TempDir::new().unwrap();
        let vault_root = tmp.path().join("TripVault");
        let service = VaultService::open(vault_root.clone()).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Safe Export".into(),
                start_date: None,
                day_count: Some(1),
            })
            .unwrap();

        // 1. Reject non-HTML extensions (e.g. ~/.zshrc or .db)
        let bad_ext = tmp.path().join("shell.zshrc");
        assert!(matches!(
            service.export_itinerary_html_to_file(&trip.id, bad_ext.to_str(), false),
            Err(VaultError::Validation(_))
        ));
        assert!(!bad_ext.exists());

        // 2. Reject target inside the Vault directory (even with .html extension)
        let in_vault = vault_root.join("itinerary.html");
        assert!(matches!(
            service.export_itinerary_html_to_file(&trip.id, in_vault.to_str(), false),
            Err(VaultError::Validation(_))
        ));
        assert!(!in_vault.exists());

        // 3. Reject traversal into the Vault directory
        let traversal_into_vault = tmp
            .path()
            .join("exports")
            .join("..")
            .join("TripVault")
            .join("escape.html");
        assert!(matches!(
            service.export_itinerary_html_to_file(&trip.id, traversal_into_vault.to_str(), false),
            Err(VaultError::Validation(_))
        ));

        // 4. Reject direct symlink targets and symlinked parent dirs pointing into Vault
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let victim = tmp.path().join("victim.html");
            std::fs::write(&victim, b"original-content").unwrap();
            let link_file = tmp.path().join("link.html");
            symlink(&victim, &link_file).unwrap();
            assert!(matches!(
                service.export_itinerary_html_to_file(&trip.id, link_file.to_str(), false),
                Err(VaultError::Validation(_))
            ));
            assert_eq!(std::fs::read_to_string(&victim).unwrap(), "original-content");

            let vault_dir_link = tmp.path().join("vault-alias");
            symlink(&vault_root, &vault_dir_link).unwrap();
            let via_dir_link = vault_dir_link.join("sneaky.html");
            assert!(matches!(
                service.export_itinerary_html_to_file(&trip.id, via_dir_link.to_str(), false),
                Err(VaultError::Validation(_))
            ));
        }

        // 5. Valid .html and .htm paths outside Vault succeed atomically with no leftover .tmp files
        let out_dir = tmp.path().join("exports");
        let valid_html = out_dir.join("safe-export.html");
        let (written_path, bytes_written) = service
            .export_itinerary_html_to_file(&trip.id, valid_html.to_str(), false)
            .unwrap();
        assert_eq!(written_path, valid_html);
        assert!(bytes_written > 100);
        assert!(std::fs::read_to_string(&valid_html)
            .unwrap()
            .contains("Safe Export"));

        let leftover_tmps: Vec<_> = std::fs::read_dir(&out_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(
            leftover_tmps.is_empty(),
            "atomic export must not leave temporary files behind"
        );
    }

    #[test]
    fn export_itinerary_html_renders_category_pills_for_categorized_entries_and_backup_cards_and_omits_when_uncategorized() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().to_path_buf()).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Kyoto Categorized".to_string(),
                start_date: None,
                day_count: Some(1),
            })
            .unwrap();

        let categories = service.list_categories(&trip.id).unwrap();
        let go_cat = categories.iter().find(|c| c.name == "Places to Go").unwrap();
        let eat_cat = categories.iter().find(|c| c.name == "Places to Eat").unwrap();
        let stay_cat = categories.iter().find(|c| c.name == "Places to Stay").unwrap();
        let tea_cat = service
            .create_category(CreateCategoryInput {
                trip_id: trip.id.clone(),
                name: "Tea & Cafes <Special>".to_string(),
                color: Some("mint".to_string()),
            })
            .unwrap();

        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let section_id = days[0].sections[0].id.clone();

        // Scheduled linked cards: categorized (sky), categorized with HTML chars (mint), uncategorized
        let shrine = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Kiyomizu-dera".to_string()),
                notes: None,
                source_url: None,
                category_id: Some(go_cat.id.clone()),
                pos_x: 0.0,
                pos_y: 0.0,
            })
            .unwrap();
        let teahouse = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Ippodo Tea".to_string()),
                notes: None,
                source_url: None,
                category_id: Some(tea_cat.id.clone()),
                pos_x: 0.0,
                pos_y: 0.0,
            })
            .unwrap();
        let uncategorized_sched = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Uncategorized Stop".to_string()),
                notes: None,
                source_url: None,
                category_id: None,
                pos_x: 0.0,
                pos_y: 0.0,
            })
            .unwrap();

        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: section_id.clone(),
                card_id: shrine.id,
                notes: None,
            })
            .unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: section_id.clone(),
                card_id: teahouse.id,
                notes: None,
            })
            .unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: section_id.clone(),
                card_id: uncategorized_sched.id,
                notes: None,
            })
            .unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id,
                title: "Shinkansen Arrival".to_string(),
                notes: None,
            })
            .unwrap();

        // Backup cards: grouped categorized (peach), ungrouped categorized (lavender), ungrouped uncategorized
        let food_group = service
            .create_group(CreateGroupInput {
                trip_id: trip.id.clone(),
                parent_group_id: None,
                title: "Evening Options".to_string(),
                color: Some("peach".to_string()),
                pos_x: 0.0,
                pos_y: 0.0,
                wrap_width: None,
            })
            .unwrap();
        let ramen = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Gion Ramen".to_string()),
                notes: None,
                source_url: None,
                category_id: Some(eat_cat.id.clone()),
                pos_x: 0.0,
                pos_y: 0.0,
            })
            .unwrap();
        service
            .move_card(MoveCardInput {
                card_id: ramen.id,
                target_group_id: Some(food_group.id),
                target_index: Some(0),
                pos_x: None,
                pos_y: None,
            })
            .unwrap();

        let _ryokan = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Backup Ryokan".to_string()),
                notes: None,
                source_url: None,
                category_id: Some(stay_cat.id.clone()),
                pos_x: 200.0,
                pos_y: 0.0,
            })
            .unwrap();
        let _plain_backup = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Plain Backup Note".to_string()),
                notes: None,
                source_url: None,
                category_id: None,
                pos_x: 400.0,
                pos_y: 0.0,
            })
            .unwrap();

        let html = service.export_itinerary_html(&trip.id, true).unwrap();

        // Helper to extract the `<article class="entry-card">...</article>` containing a title
        let article_for = |title: &str| -> String {
            let articles: Vec<&str> = html.split("<article class=\"entry-card\">").skip(1).collect();
            articles
                .into_iter()
                .find_map(|chunk| {
                    let end = chunk.find("</article>")?;
                    let body = &chunk[..end];
                    body.contains(title).then(|| body.to_string())
                })
                .unwrap_or_else(|| panic!("missing article for '{title}'"))
        };

        let shrine_article = article_for("Kiyomizu-dera");
        assert!(shrine_article.contains("category-pill"));
        assert!(shrine_article.contains("cat-sky"));
        assert!(shrine_article.contains("Places to Go"));

        let tea_article = article_for("Ippodo Tea");
        assert!(tea_article.contains("category-pill"));
        assert!(tea_article.contains("cat-mint"));
        assert!(tea_article.contains("Tea &amp; Cafes &lt;Special&gt;"));

        let uncat_sched_article = article_for("Uncategorized Stop");
        assert!(!uncat_sched_article.contains("category-pill"));

        let standalone_article = article_for("Shinkansen Arrival");
        assert!(!standalone_article.contains("category-pill"));

        let ramen_article = article_for("Gion Ramen");
        assert!(ramen_article.contains("category-pill"));
        assert!(ramen_article.contains("cat-peach"));
        assert!(ramen_article.contains("Places to Eat"));

        let ryokan_article = article_for("Backup Ryokan");
        assert!(ryokan_article.contains("category-pill"));
        assert!(ryokan_article.contains("cat-lavender"));
        assert!(ryokan_article.contains("Places to Stay"));

        let plain_backup_article = article_for("Plain Backup Note");
        assert!(!plain_backup_article.contains("category-pill"));

        // Print-safe CSS & all 7 pastel classes present
        assert!(html.contains("print-color-adjust: exact"));
        assert!(html.contains("-webkit-print-color-adjust: exact"));
        for color in ["sky", "mint", "lavender", "peach", "rose", "lemon", "sand"] {
            assert!(
                html.contains(&format!(".category-pill.cat-{color}")),
                "ITINERARY_CSS missing class for color '{color}'"
            );
        }
    }
}
