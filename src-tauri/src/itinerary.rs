use std::collections::{HashMap, HashSet};
use std::path::Path;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use chrono::{Duration, NaiveDate};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;

use crate::vault::{Card, Group, ScheduleDay, ScheduleEntry, Trip, VaultError, VaultService};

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
        let trip = self
            .list_trips()?
            .into_iter()
            .find(|t| t.id == trip_id)
            .ok_or_else(|| VaultError::NotFound(format!("Trip {trip_id}")))?;
        let days = self.get_trip_schedule_days(trip_id)?;
        let (cards, groups) = if include_backup_ideas {
            (self.list_cards(trip_id)?, self.list_groups(trip_id)?)
        } else {
            (Vec::new(), Vec::new())
        };
        let mut image_cache: HashMap<String, Option<String>> = HashMap::new();

        Ok(render_itinerary_html(
            self.vault_root(),
            &trip,
            &days,
            include_backup_ideas,
            &cards,
            &groups,
            &mut image_cache,
        ))
    }
}

fn render_itinerary_html(
    vault_root: &Path,
    trip: &Trip,
    days: &[ScheduleDay],
    include_backup_ideas: bool,
    cards: &[Card],
    groups: &[Group],
    image_cache: &mut HashMap<String, Option<String>>,
) -> String {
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
                    render_entry(&mut out, vault_root, entry, image_cache);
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
            image_cache,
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
                image_cache,
            );
        }
    }

    if let Some(ungrouped) = cards_by_group.get(&None) {
        out.push_str("<div class=\"group-section\">\n");
        out.push_str("<h3 class=\"group-heading\">Ungrouped</h3>\n");
        out.push_str("<div class=\"entries-list\">\n");
        for card in ungrouped {
            render_backup_card(out, vault_root, card, image_cache);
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

fn render_group_subtree(
    out: &mut String,
    vault_root: &Path,
    group: &Group,
    heading_level: u8,
    children_by_parent: &HashMap<Option<&str>, Vec<&Group>>,
    cards_by_group: &HashMap<Option<&str>, Vec<&Card>>,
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
            render_backup_card(out, vault_root, card, image_cache);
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
    image_cache: &mut HashMap<String, Option<String>>,
) {
    let title = card
        .title
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Untitled");
    let card_notes = card.notes.as_deref().filter(|s| !s.trim().is_empty());
    render_item_card(
        out,
        vault_root,
        title,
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
    image_cache: &mut HashMap<String, Option<String>>,
) {
    let card = entry.linked_card.as_ref();
    let title = card
        .and_then(|c| c.title.as_deref())
        .or(entry.title.as_deref())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Untitled");
    let card_notes = card.and_then(|c| c.notes.as_deref()).filter(|s| !s.trim().is_empty());
    let entry_notes = entry.notes.as_deref().filter(|s| !s.trim().is_empty());
    let source_url = card.and_then(|c| c.source_url.as_deref());
    let image_path = card.and_then(|c| c.image_path.as_deref());

    render_item_card(
        out,
        vault_root,
        title,
        card_notes,
        entry_notes,
        source_url,
        image_path,
        image_cache,
    );
}

fn render_item_card(
    out: &mut String,
    vault_root: &Path,
    title: &str,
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
    out.push_str(&format!("<h4 class=\"entry-title\">{}</h4>\n", escape_html(title)));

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

    let result = encode_downscaled_jpeg_data_uri(&vault_root.join(rel_path));
    cache.insert(rel_path.to_string(), result.clone());
    result
}

fn encode_downscaled_jpeg_data_uri(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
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
.entry-title {
  margin: 0 0 4px;
  font-size: 1rem;
  font-weight: 600;
}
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
    use tempfile::TempDir;

    use crate::vault::{
        CreateCardFromImageBytesInput, CreateCardInput, CreateGroupInput, CreateLinkedEntryInput,
        CreateStandaloneEntryInput, CreateTripInput, MoveCardInput, UpdateCardInput, VaultService,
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
}
