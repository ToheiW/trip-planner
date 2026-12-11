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
    absolutize_path, build_apple_maps_url, card_display_title, compute_trip_budget_summary,
    compute_trip_travel_summaries, decode_image_with_limits, expand_tilde_path, format_distance,
    format_duration, resolve_effective_entry_category_id, resolve_effective_entry_location,
    resolve_effective_entry_price, resolve_vault_asset_path, schedule_entry_display_title,
    BudgetRollup, BudgetStatus, Card, Category, DayTravelSummary, DistanceUnit, FullTripSnapshot,
    Group, Location, PriceRange, RouteCacheKey, RouteEstimate, ScheduleDay, ScheduleEntry,
    TravelLeg, TravelMode, TripBudgetSummary, VaultError, VaultService, DEFAULT_TRIP_CURRENCY,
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
        include_budget: bool,
    ) -> Result<String, VaultError> {
        let snapshot = self.load_full_trip_snapshot(trip_id)?;
        let cached_routes = self.load_schedule_cached_routes_map(
            &snapshot.schedule_days,
            snapshot.trip.default_travel_mode,
        )?;
        Ok(render_itinerary_html(
            self.vault_root(),
            &snapshot,
            &cached_routes,
            include_backup_ideas,
            include_budget,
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
        include_budget: bool,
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

        let cached_routes = self.load_schedule_cached_routes_map(
            &snapshot.schedule_days,
            snapshot.trip.default_travel_mode,
        )?;
        let html = render_itinerary_html(
            self.vault_root(),
            &snapshot,
            &cached_routes,
            include_backup_ideas,
            include_budget,
        );
        let bytes = html.as_bytes();
        write_file_atomically(parent, &target_path, bytes)?;
        Ok((target_path, bytes.len()))
    }

    #[cfg(test)]
    fn export_itinerary_html_after_canvas_read<F>(
        &self,
        trip_id: &str,
        include_backup_ideas: bool,
        include_budget: bool,
        after_canvas_read: F,
    ) -> Result<String, VaultError>
    where
        F: FnOnce(),
    {
        let snapshot = self.load_full_trip_snapshot_after_canvas_read(trip_id, after_canvas_read)?;
        let cached_routes = self.load_schedule_cached_routes_map(
            &snapshot.schedule_days,
            snapshot.trip.default_travel_mode,
        )?;
        Ok(render_itinerary_html(
            self.vault_root(),
            &snapshot,
            &cached_routes,
            include_backup_ideas,
            include_budget,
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

pub fn currency_symbol(currency: &str) -> String {
    let trimmed = currency.trim().to_ascii_uppercase();
    let code = if trimmed.len() == 3 && trimmed.bytes().all(|b| b.is_ascii_alphabetic()) {
        trimmed
    } else {
        DEFAULT_TRIP_CURRENCY.to_string()
    };
    match code.as_str() {
        "CNY" => "¥".to_string(),
        "USD" => "$".to_string(),
        "EUR" => "€".to_string(),
        "GBP" => "£".to_string(),
        "JPY" => "JP¥".to_string(),
        "HKD" => "HK$".to_string(),
        "TWD" => "NT$".to_string(),
        "KRW" => "₩".to_string(),
        "SGD" => "S$".to_string(),
        "AUD" => "A$".to_string(),
        "CAD" => "C$".to_string(),
        "THB" => "฿".to_string(),
        "MYR" => "RM".to_string(),
        "CHF" => "CHF ".to_string(),
        _ => format!("{code} "),
    }
}

fn format_whole_with_commas(whole: u64) -> String {
    let digits = whole.to_string();
    let bytes = digits.as_bytes();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (idx, &ch) in bytes.iter().enumerate() {
        if idx > 0 && (bytes.len() - idx) % 3 == 0 {
            out.push(',');
        }
        out.push(ch as char);
    }
    out
}

pub fn format_minor_amount(minor: i64, currency: &str) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    let whole = abs / 100;
    let cents = abs % 100;
    let symbol = currency_symbol(currency);
    let whole_formatted = format_whole_with_commas(whole);
    if cents == 0 {
        format!("{sign}{symbol}{whole_formatted}")
    } else {
        format!("{sign}{symbol}{whole_formatted}.{cents:02}")
    }
}

pub fn format_price_range(min_minor: i64, max_minor: i64, currency: &str) -> String {
    if min_minor == 0 && max_minor == 0 {
        return "Free".to_string();
    }
    if min_minor == max_minor {
        return format_minor_amount(min_minor, currency);
    }
    format!(
        "{}–{}",
        format_minor_amount(min_minor, currency),
        format_minor_amount(max_minor, currency)
    )
}

fn render_itinerary_html(
    vault_root: &Path,
    snapshot: &FullTripSnapshot,
    cached_routes: &HashMap<RouteCacheKey, RouteEstimate>,
    include_backup_ideas: bool,
    include_budget: bool,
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
    let travel_summaries =
        compute_trip_travel_summaries(days, trip.default_travel_mode, cached_routes);
    let day_travel_by_id: HashMap<&str, &DayTravelSummary> = travel_summaries
        .iter()
        .map(|summary| (summary.day_id.as_str(), summary))
        .collect();
    let incoming_leg_by_entry_id: HashMap<&str, &TravelLeg> = travel_summaries
        .iter()
        .flat_map(|summary| summary.legs.iter())
        .map(|leg| (leg.to_entry_id.as_str(), leg))
        .collect();
    let budget_summary = if include_budget {
        Some(compute_trip_budget_summary(snapshot))
    } else {
        None
    };
    let day_rollups: HashMap<&str, &BudgetRollup> = budget_summary
        .as_ref()
        .map(|summary| {
            summary
                .days
                .iter()
                .map(|day| (day.day_id.as_str(), &day.rollup))
                .collect()
        })
        .unwrap_or_default();
    let section_rollups: HashMap<&str, &BudgetRollup> = budget_summary
        .as_ref()
        .map(|summary| {
            summary
                .days
                .iter()
                .flat_map(|day| day.sections.iter())
                .map(|section| (section.section_id.as_str(), &section.rollup))
                .collect()
        })
        .unwrap_or_default();
    let budget_currency = if include_budget {
        Some(trip.currency.as_str())
    } else {
        None
    };

    let mut out = String::with_capacity(8192);
    let title_esc = escape_html(&trip.title);

    out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n");
    out.push_str("<meta charset=\"UTF-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n");
    out.push_str(&format!("<title>{title_esc} — Itinerary</title>\n"));
    out.push_str("<style>\n");
    out.push_str(ITINERARY_CSS);
    if include_budget {
        out.push_str(ITINERARY_BUDGET_CSS);
    }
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

    if let Some(summary) = budget_summary.as_ref() {
        render_budget_summary(&mut out, summary);
    }

    for (idx, day) in days.iter().enumerate() {
        let day_label = format_day_label(idx, trip.start_date.as_deref());
        out.push_str("<section class=\"day-block\">\n");
        let day_rollup = day_rollups
            .get(day.id.as_str())
            .copied()
            .filter(|r| r.has_priced_items());
        let day_travel = day_travel_by_id
            .get(day.id.as_str())
            .copied()
            .filter(|summary| summary.leg_count > 0);
        let has_budget_pill = budget_currency.is_some() && day_rollup.is_some();
        if has_budget_pill || day_travel.is_some() {
            let title_class = if has_budget_pill {
                "day-title day-title-with-budget day-title-with-meta"
            } else {
                "day-title day-title-with-meta"
            };
            out.push_str(&format!("<h2 class=\"{title_class}\"><span>"));
            out.push_str(&escape_html(&day_label));
            out.push_str("</span><span class=\"day-meta-pills\">");
            if let Some(travel) = day_travel {
                let travel_text = format_day_travel_summary_text(travel, trip.distance_unit);
                out.push_str("<span class=\"day-travel-pill\">");
                out.push_str(SVG_ROUTE_ICON);
                out.push_str(&escape_html(&travel_text));
                out.push_str("</span>");
            }
            if let (Some(currency), Some(rollup)) = (budget_currency, day_rollup) {
                let formatted = format_price_range(rollup.min_minor, rollup.max_minor, currency);
                out.push_str("<span class=\"day-budget-pill\">");
                out.push_str(&escape_html(&formatted));
                if rollup.unpriced_count > 0 {
                    out.push_str(&format!(
                        "<span class=\"unpriced-note\"> · {} unpriced</span>",
                        rollup.unpriced_count
                    ));
                }
                out.push_str("</span>");
            }
            out.push_str("</span></h2>\n");
        } else {
            out.push_str(&format!(
                "<h2 class=\"day-title\">{}</h2>\n",
                escape_html(&day_label)
            ));
        }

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
                let section_rollup = section_rollups
                    .get(section.id.as_str())
                    .copied()
                    .filter(|r| r.has_priced_items());
                if let (Some(currency), Some(rollup)) = (budget_currency, section_rollup) {
                    let formatted =
                        format_price_range(rollup.min_minor, rollup.max_minor, currency);
                    out.push_str("<h3 class=\"section-title section-title-with-budget\"><span>");
                    out.push_str(&escape_html(&section.name));
                    out.push_str("</span><span class=\"section-subtotal\">");
                    out.push_str(&escape_html(&formatted));
                    if rollup.unpriced_count > 0 {
                        out.push_str(&format!(
                            "<span class=\"unpriced-note\"> · {} unpriced</span>",
                            rollup.unpriced_count
                        ));
                    }
                    out.push_str("</span></h3>\n");
                } else {
                    out.push_str(&format!(
                        "<h3 class=\"section-title\">{}</h3>\n",
                        escape_html(&section.name)
                    ));
                }
                out.push_str("<div class=\"entries-list\">\n");
                for entry in &section.entries {
                    if let Some(leg) = incoming_leg_by_entry_id.get(entry.id.as_str()).copied() {
                        render_travel_leg(&mut out, leg, trip.distance_unit);
                    }
                    render_entry(
                        &mut out,
                        vault_root,
                        entry,
                        &categories_by_id,
                        budget_currency,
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
            budget_currency,
            &mut image_cache,
        );
    }

    out.push_str("</main>\n</body>\n</html>\n");
    out
}

fn render_budget_summary(out: &mut String, summary: &TripBudgetSummary) {
    let currency = summary.currency.as_str();
    out.push_str("<section class=\"budget-summary\" aria-label=\"Budget Summary\">\n");
    out.push_str("<div class=\"budget-summary-top\">\n");
    out.push_str("<div class=\"budget-summary-total\">\n");
    out.push_str("<span class=\"budget-summary-label\">Schedule Total</span>\n");
    out.push_str("<div class=\"budget-summary-value-row\">\n");
    if summary.total.has_priced_items() {
        let total_str = format_price_range(
            summary.total.min_minor,
            summary.total.max_minor,
            currency,
        );
        out.push_str(&format!(
            "<span class=\"budget-summary-amount\">{}</span>",
            escape_html(&total_str)
        ));
        if summary.total.unpriced_count > 0 {
            out.push_str(&format!(
                "<span class=\"unpriced-note\"> · {} unpriced</span>",
                summary.total.unpriced_count
            ));
        }
    } else if summary.total.unpriced_count > 0 {
        out.push_str(&format!(
            "<span class=\"budget-summary-empty\">No prices yet · {} unpriced</span>",
            summary.total.unpriced_count
        ));
    } else {
        out.push_str("<span class=\"budget-summary-empty\">No scheduled items</span>");
    }
    out.push_str("\n</div>\n</div>\n");

    if let Some(budget_minor) = summary.budget_minor {
        let budget_str = format_minor_amount(budget_minor, currency);
        out.push_str("<div class=\"budget-summary-cap\">\n");
        out.push_str(&format!(
            "<span class=\"budget-summary-label\">Budget · {}</span>\n",
            escape_html(&budget_str)
        ));
        if let Some(status) = summary.status.as_ref() {
            let (status_class, status_text) = format_budget_status_badge(status, currency);
            out.push_str(&format!(
                "<span class=\"budget-status-pill {status_class}\">{}</span>\n",
                escape_html(&status_text)
            ));
        }
        out.push_str("</div>\n");
    }
    out.push_str("</div>\n");

    if !summary.categories.is_empty() {
        out.push_str("<div class=\"budget-categories\">\n");
        for cat in &summary.categories {
            let dot_class = cat
                .color
                .as_deref()
                .map(category_color_class)
                .unwrap_or("cat-uncategorized");
            out.push_str("<div class=\"budget-category-row\">\n");
            out.push_str(&format!(
                "<span class=\"budget-category-name\"><span class=\"budget-cat-dot {dot_class}\" aria-hidden=\"true\"></span>{}</span>\n",
                escape_html(&cat.category_name)
            ));
            out.push_str("<span class=\"budget-category-amount\">");
            if cat.rollup.has_priced_items() {
                let formatted = format_price_range(
                    cat.rollup.min_minor,
                    cat.rollup.max_minor,
                    currency,
                );
                out.push_str(&escape_html(&formatted));
                if cat.rollup.unpriced_count > 0 {
                    out.push_str(&format!(
                        "<span class=\"unpriced-note\"> · {} unpriced</span>",
                        cat.rollup.unpriced_count
                    ));
                }
            } else {
                out.push_str(&format!(
                    "<span class=\"unpriced-note\">{} unpriced</span>",
                    cat.rollup.unpriced_count
                ));
            }
            out.push_str("</span>\n</div>\n");
        }
        out.push_str("</div>\n");
    }

    out.push_str("</section>\n");
}

fn format_budget_status_badge(status: &BudgetStatus, currency: &str) -> (&'static str, String) {
    match status {
        BudgetStatus::Within {
            remaining_min_minor,
            remaining_max_minor,
        } => {
            let detail = if remaining_min_minor == remaining_max_minor {
                format!("{} left", format_minor_amount(*remaining_min_minor, currency))
            } else {
                format!(
                    "{}–{} left",
                    format_minor_amount(*remaining_min_minor, currency),
                    format_minor_amount(*remaining_max_minor, currency)
                )
            };
            ("budget-status-within", format!("Within budget · {detail}"))
        }
        BudgetStatus::Straddling {
            overage_max_minor, ..
        } => (
            "budget-status-straddling",
            format!(
                "Straddling budget · up to {} over",
                format_minor_amount(*overage_max_minor, currency)
            ),
        ),
        BudgetStatus::Over {
            overage_min_minor,
            overage_max_minor,
        } => {
            let detail = if overage_min_minor == overage_max_minor {
                format!("{} over", format_minor_amount(*overage_min_minor, currency))
            } else {
                format!(
                    "{}–{} over",
                    format_minor_amount(*overage_min_minor, currency),
                    format_minor_amount(*overage_max_minor, currency)
                )
            };
            ("budget-status-over", format!("Over budget · {detail}"))
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_backup_ideas_appendix(
    out: &mut String,
    vault_root: &Path,
    days: &[ScheduleDay],
    cards: &[Card],
    groups: &[Group],
    categories_by_id: &HashMap<&str, &Category>,
    budget_currency: Option<&str>,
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
                budget_currency,
                image_cache,
            );
        }
    }

    if let Some(ungrouped) = cards_by_group.get(&None) {
        out.push_str("<div class=\"group-section\">\n");
        out.push_str("<h3 class=\"group-heading\">Ungrouped</h3>\n");
        out.push_str("<div class=\"entries-list\">\n");
        for card in ungrouped {
            render_backup_card(
                out,
                vault_root,
                card,
                categories_by_id,
                budget_currency,
                image_cache,
            );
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
    budget_currency: Option<&str>,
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
            render_backup_card(
                out,
                vault_root,
                card,
                categories_by_id,
                budget_currency,
                image_cache,
            );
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
                budget_currency,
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
    budget_currency: Option<&str>,
    image_cache: &mut HashMap<String, Option<String>>,
) {
    let title = card_display_title(card);
    let card_notes = card.notes.as_deref().filter(|s| !s.trim().is_empty());
    let category = card
        .category_id
        .as_deref()
        .and_then(|cid| categories_by_id.get(cid).copied());
    let price_pill = budget_currency.and_then(|currency| {
        match (card.price_min_minor, card.price_max_minor) {
            (Some(min_minor), Some(max_minor)) => {
                let range = PriceRange {
                    min_minor,
                    max_minor,
                };
                Some((
                    format_price_range(range.min_minor, range.max_minor, currency),
                    range.is_free(),
                    false,
                ))
            }
            _ => None,
        }
    });
    render_item_card(
        out,
        vault_root,
        title,
        category,
        price_pill.as_ref().map(|(text, is_free, is_override)| {
            (text.as_str(), *is_free, *is_override)
        }),
        card.location.as_ref(),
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
    budget_currency: Option<&str>,
    image_cache: &mut HashMap<String, Option<String>>,
) {
    let card = entry.linked_card.as_ref();
    let title = schedule_entry_display_title(entry);
    let category = resolve_effective_entry_category_id(entry)
        .and_then(|cid| categories_by_id.get(cid).copied());
    let card_notes = card.and_then(|c| c.notes.as_deref()).filter(|s| !s.trim().is_empty());
    let entry_notes = entry.notes.as_deref().filter(|s| !s.trim().is_empty());
    let source_url = card.and_then(|c| c.source_url.as_deref());
    let image_path = card.and_then(|c| c.image_path.as_deref());
    let price_pill = budget_currency.and_then(|currency| {
        let effective = resolve_effective_entry_price(entry);
        effective.range.map(|range| {
            (
                format_price_range(range.min_minor, range.max_minor, currency),
                range.is_free(),
                effective.is_override,
            )
        })
    });

    let location = resolve_effective_entry_location(entry);

    render_item_card(
        out,
        vault_root,
        title,
        category,
        price_pill.as_ref().map(|(text, is_free, is_override)| {
            (text.as_str(), *is_free, *is_override)
        }),
        location,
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
    price_pill: Option<(&str, bool, bool)>,
    location: Option<&Location>,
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
    if let Some((price_text, is_free, is_override)) = price_pill {
        let mut classes = String::from("price-pill");
        if is_free {
            classes.push_str(" price-pill-free");
        }
        if is_override {
            classes.push_str(" price-pill-override");
        }
        out.push_str(&format!(
            "<span class=\"{classes}\">{}</span>\n",
            escape_html(price_text)
        ));
    }
    out.push_str("</div>\n");

    if let Some(loc) = location {
        let maps_url = build_apple_maps_url(loc);
        out.push_str("<div class=\"entry-location\">");
        out.push_str(SVG_PIN_ICON);
        out.push_str(&format!(
            "<a class=\"location-link\" href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\">{}</a>",
            escape_html(&maps_url),
            escape_html(&loc.name)
        ));
        if let Some(addr) = loc.address.as_deref().filter(|a| !a.trim().is_empty()) {
            out.push_str(&format!(
                "<span class=\"location-address\"> · {}</span>",
                escape_html(addr)
            ));
        }
        out.push_str("</div>\n");
    }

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

fn format_day_travel_summary_text(summary: &DayTravelSummary, unit: DistanceUnit) -> String {
    let dist = format_distance(summary.total_distance_meters as f64, unit);
    if summary.total_distance_meters == 0 && !summary.has_estimates {
        return "Same spot".to_string();
    }
    if summary.routed_leg_count == 0 {
        return format!("~{dist}");
    }
    let dur = format_duration(summary.total_duration_seconds);
    if summary.has_estimates {
        format!("{dur} · ~{dist} (+{} est.)", summary.estimated_leg_count)
    } else {
        format!("{dur} · {dist}")
    }
}

fn travel_mode_svg(mode: TravelMode) -> &'static str {
    match mode {
        TravelMode::Driving => SVG_DRIVING_ICON,
        TravelMode::Transit => SVG_TRANSIT_ICON,
        TravelMode::Walking => SVG_WALKING_ICON,
    }
}

fn render_travel_leg(out: &mut String, leg: &TravelLeg, unit: DistanceUnit) {
    let pill_class = if leg.is_estimate {
        "travel-leg-pill travel-leg-pill-estimate"
    } else if leg.is_mode_override {
        "travel-leg-pill travel-leg-pill-override"
    } else {
        "travel-leg-pill"
    };
    let label = if leg.is_same_spot {
        "Same spot".to_string()
    } else {
        let dist = format_distance(leg.distance_meters as f64, unit);
        match leg.duration_seconds {
            Some(secs) if !leg.is_estimate => format!("{} · {}", format_duration(secs), dist),
            _ => format!("~{dist}"),
        }
    };
    out.push_str("<div class=\"travel-leg-connector\">\n");
    out.push_str(&format!("<span class=\"{pill_class}\">"));
    out.push_str(travel_mode_svg(leg.travel_mode));
    out.push_str(&escape_html(&label));
    if leg.crosses_section {
        out.push_str(&format!(
            "<span class=\"travel-leg-from\"> · from {}</span>",
            escape_html(&leg.from_title)
        ));
    }
    out.push_str("</span>\n</div>\n");
}

const SVG_PIN_ICON: &str = "<svg class=\"inline-icon\" width=\"13\" height=\"13\" viewBox=\"0 0 16 16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"M8 14.2s4.5-3.7 4.5-7.4a4.5 4.5 0 1 0-9 0c0 3.7 4.5 7.4 4.5 7.4Z\"/><circle cx=\"8\" cy=\"6.8\" r=\"1.6\"/></svg>";
const SVG_ROUTE_ICON: &str = "<svg class=\"inline-icon\" width=\"13\" height=\"13\" viewBox=\"0 0 16 16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><circle cx=\"3.5\" cy=\"12\" r=\"1.7\"/><circle cx=\"12.5\" cy=\"4\" r=\"1.7\"/><path d=\"M5.2 12H8a2 2 0 0 0 0-4H7.5a2 2 0 0 1 0-4h3.3\"/></svg>";
const SVG_DRIVING_ICON: &str = "<svg class=\"inline-icon\" width=\"13\" height=\"13\" viewBox=\"0 0 16 16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"M2.5 9.5 3.8 5.6A1.5 1.5 0 0 1 5.2 4.5h5.6a1.5 1.5 0 0 1 1.4 1.1l1.3 3.9\"/><rect x=\"2\" y=\"9\" width=\"12\" height=\"3.5\" rx=\"1\"/><circle cx=\"4.5\" cy=\"12.8\" r=\"0.9\"/><circle cx=\"11.5\" cy=\"12.8\" r=\"0.9\"/></svg>";
const SVG_TRANSIT_ICON: &str = "<svg class=\"inline-icon\" width=\"13\" height=\"13\" viewBox=\"0 0 16 16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><rect x=\"3.2\" y=\"2.2\" width=\"9.6\" height=\"9.6\" rx=\"2\"/><path d=\"M3.2 7.2h9.6\"/><path d=\"M5.5 11.8 4 14\"/><path d=\"M10.5 11.8 12 14\"/><circle cx=\"5.6\" cy=\"9.6\" r=\"0.6\" fill=\"currentColor\" stroke=\"none\"/><circle cx=\"10.4\" cy=\"9.6\" r=\"0.6\" fill=\"currentColor\" stroke=\"none\"/></svg>";
const SVG_WALKING_ICON: &str = "<svg class=\"inline-icon\" width=\"13\" height=\"13\" viewBox=\"0 0 16 16\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><circle cx=\"8.5\" cy=\"2.8\" r=\"1.3\"/><path d=\"M8.2 5.2 6.8 9.2l2.7 1.8.8 3.2\"/><path d=\"M6.8 9.2 5 14.2\"/><path d=\"M5.4 7.3 7.8 5.6l2.5 1.6 1.5-.6\"/></svg>";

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
.day-title-with-meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.day-meta-pills {
  display: inline-flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}
.day-travel-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 2px 10px;
  border-radius: 9999px;
  background: #f1f5f9;
  border: 1px solid var(--border);
  font-size: 0.76rem;
  font-weight: 500;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
  -webkit-print-color-adjust: exact;
  print-color-adjust: exact;
}
.inline-icon {
  flex-shrink: 0;
  vertical-align: -2px;
}
.entry-location {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
  margin-top: 6px;
  font-size: 0.82rem;
  color: var(--muted);
}
.location-link {
  color: #0f766e;
  font-weight: 500;
  text-decoration: none;
}
.location-link:hover {
  text-decoration: underline;
}
.location-address {
  color: var(--muted);
  font-size: 0.78rem;
}
.travel-leg-connector {
  display: flex;
  align-items: center;
  justify-content: center;
  margin: -4px 0;
}
.travel-leg-pill {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 2px 10px;
  border-radius: 9999px;
  background: #f8fafc;
  border: 1px solid var(--border);
  font-size: 0.75rem;
  font-weight: 500;
  color: var(--text);
  font-variant-numeric: tabular-nums;
  -webkit-print-color-adjust: exact;
  print-color-adjust: exact;
}
.travel-leg-pill-estimate {
  border-style: dashed;
  color: var(--muted);
}
.travel-leg-pill-override {
  background: #f0fdfa;
  border-color: #99f6e4;
  color: #115e59;
}
.travel-leg-from {
  font-weight: 400;
  color: var(--muted);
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

const ITINERARY_BUDGET_CSS: &str = r#"
.budget-summary {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 12px;
  padding: 14px 16px;
  margin-bottom: 24px;
  box-shadow: 0 1px 2px rgba(15, 23, 42, 0.04);
  -webkit-print-color-adjust: exact;
  print-color-adjust: exact;
}
.budget-summary-top {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  justify-content: space-between;
  gap: 12px 16px;
}
.budget-summary-label {
  display: block;
  font-size: 0.72rem;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: var(--muted);
  margin-bottom: 2px;
}
.budget-summary-value-row {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 4px;
  font-variant-numeric: tabular-nums;
}
.budget-summary-amount {
  font-size: 1.2rem;
  font-weight: 700;
  color: var(--text);
  font-variant-numeric: tabular-nums;
}
.budget-summary-empty {
  font-size: 0.9rem;
  color: var(--muted);
}
.budget-summary-cap {
  text-align: right;
  font-variant-numeric: tabular-nums;
}
.budget-status-pill {
  display: inline-block;
  margin-top: 2px;
  padding: 2px 10px;
  border-radius: 9999px;
  border: 1px solid transparent;
  font-size: 0.76rem;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  -webkit-print-color-adjust: exact;
  print-color-adjust: exact;
}
.budget-status-within { background: #ecfdf5; border-color: #a7f3d0; color: #065f46; }
.budget-status-straddling { background: #fffbeb; border-color: #fde68a; color: #92400e; }
.budget-status-over { background: #fef2f2; border-color: #fecaca; color: #991b1b; }
.budget-categories {
  margin-top: 12px;
  padding-top: 10px;
  border-top: 1px solid var(--border);
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: 6px 16px;
}
.budget-category-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 0.82rem;
}
.budget-category-name {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--text);
  font-weight: 500;
  min-width: 0;
}
.budget-cat-dot {
  width: 6px;
  height: 6px;
  border-radius: 9999px;
  flex-shrink: 0;
  -webkit-print-color-adjust: exact;
  print-color-adjust: exact;
}
.budget-cat-dot.cat-sky { background: #0284c7; }
.budget-cat-dot.cat-mint { background: #059669; }
.budget-cat-dot.cat-lavender { background: #7c3aed; }
.budget-cat-dot.cat-peach { background: #ea580c; }
.budget-cat-dot.cat-rose { background: #e11d48; }
.budget-cat-dot.cat-lemon { background: #ca8a04; }
.budget-cat-dot.cat-sand { background: #78716c; }
.budget-cat-dot.cat-uncategorized { background: #94a3b8; }
.budget-category-amount {
  font-weight: 600;
  color: var(--text);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.day-title-with-budget {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.day-budget-pill {
  display: inline-flex;
  align-items: baseline;
  padding: 2px 10px;
  border-radius: 9999px;
  background: #f1f5f9;
  border: 1px solid var(--border);
  font-size: 0.78rem;
  font-weight: 600;
  color: var(--text);
  font-variant-numeric: tabular-nums;
  -webkit-print-color-adjust: exact;
  print-color-adjust: exact;
}
.section-title-with-budget {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
}
.section-subtotal {
  font-size: 0.78rem;
  font-weight: 600;
  text-transform: none;
  letter-spacing: 0;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}
.price-pill {
  display: inline-flex;
  align-items: center;
  padding: 2px 8px;
  border-radius: 9999px;
  background: #f1f5f9;
  border: 1px solid #cbd5e1;
  color: var(--text);
  font-size: 0.72rem;
  font-weight: 600;
  line-height: 1.3;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
  -webkit-print-color-adjust: exact;
  print-color-adjust: exact;
}
.price-pill-free {
  color: var(--muted);
  font-weight: 500;
}
.price-pill-override {
  background: #f0fdfa;
  border-color: #99f6e4;
  color: #115e59;
}
.unpriced-note {
  font-weight: 400;
  color: var(--muted);
  font-size: 0.75rem;
}
@media print {
  .budget-summary {
    break-inside: avoid;
    page-break-inside: avoid;
    box-shadow: none;
    border-color: #cbd5e1;
  }
  .budget-status-pill, .day-budget-pill, .price-pill, .budget-cat-dot {
    -webkit-print-color-adjust: exact;
    print-color-adjust: exact;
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
        DistanceUnit, Location, RouteCacheKey, TravelMode,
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
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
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
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: None,
                travel_mode_override: None,
            })
            .unwrap();

        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: day1_morning.id.clone(),
                title: "Cambugahay Falls".to_string(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: None,
                travel_mode_override: None,
            })
            .unwrap();

        let html = service.export_itinerary_html(&trip.id, false, false).unwrap();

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
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
            })
            .unwrap();

        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let section_id = days[0].sections[0].id.clone();

        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: section_id.clone(),
                card_id: card.id.clone(),
                notes: Some("Check in at 2pm".to_string()),
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();

        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id,
                card_id: unsafe_card.id.clone(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();

        let html = service.export_itinerary_html(&trip.id, false, false).unwrap();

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
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
            })
            .unwrap();

        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: days[0].sections[0].id.clone(),
                card_id: coco_grove.id.clone(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();

        let html_off = service.export_itinerary_html(&trip.id, false, false).unwrap();
        assert!(!html_off.contains("Backup Ideas"));
        assert!(!html_off.contains("Baha Bar"));
        assert!(!html_off.contains("Backup Ferry"));

        let html_on = service.export_itinerary_html(&trip.id, true, false).unwrap();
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
                .export_itinerary_html("missing-trip", include_backup_ideas, false)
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
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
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
                    price_min_minor: None,
                    price_max_minor: None,
                    location: None,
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
                    price_min_minor: None,
                    price_max_minor: None,
                    location: None,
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
                    price_min_minor: None,
                    price_max_minor: None,
                    location: None,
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
                    price_min_minor: None,
                    price_max_minor: None,
                    location: None,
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
                    price_min_minor: None,
                    price_max_minor: None,
                    travel_mode_override: None,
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
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: None,
                travel_mode_override: None,
            })
            .unwrap();
        let standalone_ws = service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: section_id.clone(),
                title: "Placeholder WS".to_string(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: None,
                travel_mode_override: None,
            })
            .unwrap();
        let standalone_empty = service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: section_id.clone(),
                title: "Placeholder Empty".to_string(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: None,
                travel_mode_override: None,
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

        let html = service.export_itinerary_html(&trip.id, true, false).unwrap();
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
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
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
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();

        let html = reader
            .export_itinerary_html_after_canvas_read(&trip.id, true, false, || {
                writer
                    .update_trip(UpdateTripInput {
                        id: trip.id.clone(),
                        title: "Updated Trip".to_string(),
                        start_date: Some("2026-09-15".to_string()),
                        day_count: None,
                        trim_mode: None,
                        currency: None,
                        budget_minor: None,
                        default_travel_mode: None,
                        distance_unit: None,
                    })
                    .unwrap();
                writer
                    .update_card(UpdateCardInput {
                        id: scheduled_card.id.clone(),
                        title: Some("Updated Scheduled Card".to_string()),
                        notes: None,
                        source_url: None,
                        category_id: None,
                        price_min_minor: None,
                        price_max_minor: None,
                        location: None,
                    })
                    .unwrap();
                writer
                    .update_card(UpdateCardInput {
                        id: backup_card.id.clone(),
                        title: Some("Updated Backup Card".to_string()),
                        notes: None,
                        source_url: None,
                        category_id: None,
                        price_min_minor: None,
                        price_max_minor: None,
                        location: None,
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
                        price_min_minor: None,
                        price_max_minor: None,
                        category_id: None,
                        location: None,
                        travel_mode_override: None,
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
        let updated_html = reader.export_itinerary_html(&trip.id, true, false).unwrap();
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
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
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
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();

        // Large Trip: 5 days, 3 sections/day, 3 groups, reused card across all days + standalone entries + backups
        let large_trip = service
            .create_trip(CreateTripInput {
                title: "Large Export Trip".to_string(),
                start_date: Some("2026-07-01".to_string()),
                day_count: Some(5),
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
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
                    price_min_minor: None,
                    price_max_minor: None,
                    location: None,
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
                    price_min_minor: None,
                    price_max_minor: None,
                    travel_mode_override: None,
                })
                .unwrap();
            service
                .create_standalone_entry(CreateStandaloneEntryInput {
                    section_id: morning.id,
                    title: format!("Morning Plan {}", day_idx + 1),
                    notes: None,
                    price_min_minor: None,
                    price_max_minor: None,
                    category_id: None,
                    location: None,
                    travel_mode_override: None,
                })
                .unwrap();
            service
                .create_linked_entry(CreateLinkedEntryInput {
                    section_id: evening.id,
                    card_id: reused_card.id.clone(),
                    notes: None,
                    price_min_minor: None,
                    price_max_minor: None,
                    travel_mode_override: None,
                })
                .unwrap();
        }

        let (small_q_off, small_html_off) = service
            .count_sql_statements(|| service.export_itinerary_html(&small_trip.id, false, false).unwrap());
        let (large_q_off, large_html_off) = service
            .count_sql_statements(|| service.export_itinerary_html(&large_trip.id, false, false).unwrap());
        let (small_q_on, small_html_on) = service
            .count_sql_statements(|| service.export_itinerary_html(&small_trip.id, true, false).unwrap());
        let (large_q_on, large_html_on) = service
            .count_sql_statements(|| service.export_itinerary_html(&large_trip.id, true, false).unwrap());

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
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
            })
            .unwrap();

        // 1. Reject non-HTML extensions (e.g. ~/.zshrc or .db)
        let bad_ext = tmp.path().join("shell.zshrc");
        assert!(matches!(
            service.export_itinerary_html_to_file(&trip.id, bad_ext.to_str(), false, false),
            Err(VaultError::Validation(_))
        ));
        assert!(!bad_ext.exists());

        // 2. Reject target inside the Vault directory (even with .html extension)
        let in_vault = vault_root.join("itinerary.html");
        assert!(matches!(
            service.export_itinerary_html_to_file(&trip.id, in_vault.to_str(), false, false),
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
            service.export_itinerary_html_to_file(
                &trip.id,
                traversal_into_vault.to_str(),
                false,
                false
            ),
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
                service.export_itinerary_html_to_file(&trip.id, link_file.to_str(), false, false),
                Err(VaultError::Validation(_))
            ));
            assert_eq!(std::fs::read_to_string(&victim).unwrap(), "original-content");

            let vault_dir_link = tmp.path().join("vault-alias");
            symlink(&vault_root, &vault_dir_link).unwrap();
            let via_dir_link = vault_dir_link.join("sneaky.html");
            assert!(matches!(
                service.export_itinerary_html_to_file(&trip.id, via_dir_link.to_str(), false, false),
                Err(VaultError::Validation(_))
            ));
        }

        // 5. Valid .html and .htm paths outside Vault succeed atomically with no leftover .tmp files
        let out_dir = tmp.path().join("exports");
        let valid_html = out_dir.join("safe-export.html");
        let (written_path, bytes_written) = service
            .export_itinerary_html_to_file(&trip.id, valid_html.to_str(), false, false)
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
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
            })
            .unwrap();

        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: section_id.clone(),
                card_id: shrine.id,
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: section_id.clone(),
                card_id: teahouse.id,
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: section_id.clone(),
                card_id: uncategorized_sched.id,
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id,
                title: "Shinkansen Arrival".to_string(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: None,
                travel_mode_override: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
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
                price_min_minor: None,
                price_max_minor: None,
                location: None,
            })
            .unwrap();

        let html = service.export_itinerary_html(&trip.id, true, false).unwrap();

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

    #[test]
    fn format_price_and_currency_symbols_match_design_brief() {
        use super::{currency_symbol, format_minor_amount, format_price_range};

        assert_eq!(currency_symbol("CNY"), "¥");
        assert_eq!(currency_symbol("cny"), "¥");
        assert_eq!(currency_symbol("JPY"), "JP¥");
        assert_eq!(currency_symbol("USD"), "$");
        assert_eq!(currency_symbol("EUR"), "€");
        assert_eq!(currency_symbol("GBP"), "£");
        assert_eq!(currency_symbol("CAD"), "C$");
        assert_eq!(currency_symbol("CHF"), "CHF ");
        assert_eq!(currency_symbol("NZD"), "NZD ");

        assert_eq!(format_minor_amount(50_000, "CNY"), "¥500");
        assert_eq!(format_minor_amount(125_050, "CNY"), "¥1,250.50");
        assert_eq!(format_minor_amount(48_000, "JPY"), "JP¥480");
        assert_eq!(format_minor_amount(1_250, "USD"), "$12.50");

        assert_eq!(format_price_range(0, 0, "CNY"), "Free");
        assert_eq!(format_price_range(48_000, 48_000, "CNY"), "¥480");
        assert_eq!(format_price_range(48_000, 65_000, "CNY"), "¥480–¥650");
        assert_eq!(format_price_range(0, 20_000, "CNY"), "¥0–¥200");
        assert_eq!(format_price_range(12_500, 15_000, "NZD"), "NZD 125–NZD 150");
    }

    #[test]
    fn export_itinerary_html_omits_all_budget_markup_when_include_budget_is_false() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().to_path_buf()).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Kyoto Quiet Export".to_string(),
                start_date: Some("2026-10-01".to_string()),
                day_count: Some(1),
                currency: Some("JPY".to_string()),
                budget_minor: Some(500_000),
                default_travel_mode: None,
                distance_unit: None,
            })
            .unwrap();
        let categories = service.list_categories(&trip.id).unwrap();
        let eat_cat = categories
            .iter()
            .find(|c| c.name == "Places to Eat")
            .unwrap();

        let card = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Nishiki Market".to_string()),
                notes: None,
                source_url: None,
                pos_x: 0.0,
                pos_y: 0.0,
                category_id: Some(eat_cat.id.clone()),
                price_min_minor: Some(150_000),
                price_max_minor: Some(250_000),
                location: None,
            })
            .unwrap();
        let _backup_card = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Backup Kaiseki".to_string()),
                notes: None,
                source_url: None,
                pos_x: 100.0,
                pos_y: 0.0,
                category_id: Some(eat_cat.id.clone()),
                price_min_minor: Some(800_000),
                price_max_minor: Some(800_000),
                location: None,
            })
            .unwrap();

        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let section_id = days[0].sections[0].id.clone();

        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: section_id.clone(),
                card_id: card.id.clone(),
                notes: None,
                price_min_minor: Some(180_000),
                price_max_minor: Some(180_000),
                travel_mode_override: None,
            })
            .unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id,
                title: "Ramen Stop".to_string(),
                notes: None,
                price_min_minor: Some(120_000),
                price_max_minor: Some(120_000),
                category_id: Some(eat_cat.id.clone()),
                location: None,
                travel_mode_override: None,
            })
            .unwrap();

        let html = service.export_itinerary_html(&trip.id, true, false).unwrap();

        assert!(!html.contains("budget-summary"));
        assert!(!html.contains("day-budget-pill"));
        assert!(!html.contains("section-subtotal"));
        assert!(!html.contains("price-pill"));
        assert!(!html.contains("JP¥"));

        // Categorized standalone entry still displays its Category pill.
        let ramen_pos = html.find("Ramen Stop").unwrap();
        let ramen_chunk = &html[ramen_pos..ramen_pos + 300];
        assert!(ramen_chunk.contains("category-pill"));
        assert!(ramen_chunk.contains("Places to Eat"));
    }

    #[test]
    fn export_itinerary_html_renders_budget_summary_rollups_statuses_and_price_pills() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().to_path_buf()).unwrap();
        let trip = service
            .create_trip(CreateTripInput {
                title: "Chengdu Food & Pandas".to_string(),
                start_date: Some("2026-09-10".to_string()),
                day_count: Some(2),
                currency: Some("CNY".to_string()),
                budget_minor: Some(100_000), // ¥1,000,
                default_travel_mode: None,
                distance_unit: None,
            })
            .unwrap();

        let categories = service.list_categories(&trip.id).unwrap();
        let go_cat = categories.iter().find(|c| c.name == "Places to Go").unwrap();
        let eat_cat = categories
            .iter()
            .find(|c| c.name == "Places to Eat")
            .unwrap();
        let stay_cat = categories
            .iter()
            .find(|c| c.name == "Places to Stay")
            .unwrap();

        let hotel_card = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Boutique Courtyard Hotel".to_string()),
                notes: None,
                source_url: None,
                pos_x: 0.0,
                pos_y: 0.0,
                category_id: Some(stay_cat.id.clone()),
                price_min_minor: Some(40_000), // ¥400–¥600
                price_max_minor: Some(60_000),
                location: None,
            })
            .unwrap();
        let park_card = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("People's Park".to_string()),
                notes: None,
                source_url: None,
                pos_x: 100.0,
                pos_y: 0.0,
                category_id: Some(go_cat.id.clone()),
                price_min_minor: Some(0),
                price_max_minor: Some(0),
                location: None,
            })
            .unwrap();
        let _backup_card = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Backup Hotpot".to_string()),
                notes: None,
                source_url: None,
                pos_x: 200.0,
                pos_y: 0.0,
                category_id: Some(eat_cat.id.clone()),
                price_min_minor: Some(18_000),
                price_max_minor: Some(25_000),
                location: None,
            })
            .unwrap();

        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let day1_all_day = days[0].sections[0].id.clone();
        let day1_dinner = service.create_section(&days[0].id, "Dinner").unwrap();
        let day2_all_day = days[1].sections[0].id.clone();

        // Day 1 All-Day: hotel inherited (¥400–¥600) + People's Park Free (0–0) + unpriced taxi (uncategorized)
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: day1_all_day.clone(),
                card_id: hotel_card.id.clone(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: day1_all_day.clone(),
                card_id: park_card.id.clone(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: None,
            })
            .unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: day1_all_day,
                title: "Airport Metro".to_string(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: None,
                travel_mode_override: None,
            })
            .unwrap();

        // Day 1 Dinner: standalone categorized entry (¥120.50)
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: day1_dinner.id.clone(),
                title: "Sichuan Noodles".to_string(),
                notes: None,
                price_min_minor: Some(12_050),
                price_max_minor: Some(12_050),
                category_id: Some(eat_cat.id.clone()),
                location: None,
                travel_mode_override: None,
            })
            .unwrap();

        // Day 2 All-Day: hotel overridden to ¥350 (exact override)
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: day2_all_day,
                card_id: hotel_card.id.clone(),
                notes: Some("Weekday flash sale".to_string()),
                price_min_minor: Some(35_000),
                price_max_minor: Some(35_000),
                travel_mode_override: None,
            })
            .unwrap();

        // Total = ¥400–¥600 + ¥0 + ¥120.50 + ¥350 = ¥870.50–¥1,070.50 (1 unpriced)
        // Budget = ¥1,000 => Straddling (up to ¥70.50 over)
        let html = service.export_itinerary_html(&trip.id, true, true).unwrap();

        assert!(html.contains("class=\"budget-summary\""));
        assert!(html.contains("¥870.50–¥1,070.50"));
        assert!(html.contains("· 1 unpriced"));
        assert!(html.contains("Budget · ¥1,000"));
        assert!(html.contains("budget-status-straddling"));
        assert!(html.contains("Straddling budget · up to ¥70.50 over"));
        assert!(html.contains("Places to Stay"));
        assert!(html.contains("¥750–¥950"));
        assert!(html.contains("Places to Eat"));
        assert!(html.contains("¥120.50"));
        assert!(html.contains("Places to Go"));
        assert!(html.contains("Uncategorized"));

        // Day totals & section subtotals
        assert!(html.contains("day-budget-pill"));
        assert!(html.contains("¥520.50–¥720.50")); // Day 1 total
        assert!(html.contains("¥350")); // Day 2 total + override
        assert!(html.contains("section-subtotal"));
        assert!(html.contains("¥400–¥600")); // Day 1 All-Day subtotal

        // Price pills (including Free, override, and backup card)
        assert!(html.contains("price-pill price-pill-free"));
        assert!(html.contains(">Free<"));
        assert!(html.contains("price-pill price-pill-override"));
        assert!(html.contains("Backup Hotpot"));
        assert!(html.contains("¥180–¥250"));
        assert!(html.contains("tabular-nums"));

        // Test Within budget status (raise budget to ¥1,500)
        service
            .update_trip(UpdateTripInput {
                id: trip.id.clone(),
                title: trip.title.clone(),
                start_date: trip.start_date.clone(),
                day_count: Some(2),
                trim_mode: None,
                currency: Some("CNY".to_string()),
                budget_minor: Some(Some(150_000)),
                default_travel_mode: None,
                distance_unit: None,
            })
            .unwrap();
        let within_html = service.export_itinerary_html(&trip.id, false, true).unwrap();
        assert!(within_html.contains("budget-status-within"));
        assert!(within_html.contains("Within budget · ¥429.50–¥629.50 left"));

        // Test Over budget status (lower budget to ¥500)
        service
            .update_trip(UpdateTripInput {
                id: trip.id.clone(),
                title: trip.title.clone(),
                start_date: trip.start_date.clone(),
                day_count: Some(2),
                trim_mode: None,
                currency: Some("CNY".to_string()),
                budget_minor: Some(Some(50_000)),
                default_travel_mode: None,
                distance_unit: None,
            })
            .unwrap();
        let over_html = service.export_itinerary_html(&trip.id, false, true).unwrap();
        assert!(over_html.contains("budget-status-over"));
        assert!(over_html.contains("Over budget · ¥370.50–¥570.50 over"));
    }

    #[test]
    fn export_itinerary_html_renders_locations_apple_maps_links_travel_legs_and_daily_summaries() {
        let tmp = TempDir::new().unwrap();
        let service = VaultService::open(tmp.path().join("TripVault")).unwrap();

        let trip = service
            .create_trip(CreateTripInput {
                title: "Kyoto Walk".into(),
                start_date: Some("2026-04-01".into()),
                day_count: Some(2),
                currency: Some("JPY".into()),
                budget_minor: None,
                default_travel_mode: Some(TravelMode::Driving),
                distance_unit: Some(DistanceUnit::Km),
            })
            .unwrap();

        let days = service.get_trip_schedule_days(&trip.id).unwrap();
        let day1_all_day = days[0].sections[0].id.clone();
        let day1_morning = service.create_section(&days[0].id, "Morning").unwrap().id;
        let day2_all_day = days[1].sections[0].id.clone();

        let loc_station = Location {
            name: "Kyoto Station".into(),
            address: Some("Shimogyo Ward, Kyoto".into()),
            latitude: 34.985849,
            longitude: 135.758767,
        };
        let loc_inari = Location {
            name: "Fushimi Inari".into(),
            address: Some("68 Fukakusa, Kyoto".into()),
            latitude: 34.967140,
            longitude: 135.772672,
        };
        let loc_kiyomizu = Location {
            name: "Kiyomizu-dera".into(),
            address: None,
            latitude: 34.994856,
            longitude: 135.785046,
        };
        let loc_backup = Location {
            name: "Nishiki Market".into(),
            address: Some("Nakagyo Ward, Kyoto".into()),
            latitude: 35.005011,
            longitude: 135.764928,
        };

        // Located scheduled card + located backup card
        let inari_card = service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Fushimi Inari Shrine".into()),
                notes: None,
                source_url: None,
                category_id: None,
                price_min_minor: None,
                price_max_minor: None,
                location: Some(loc_inari.clone()),
                pos_x: 0.0,
                pos_y: 0.0,
            })
            .unwrap();
        service
            .create_card(CreateCardInput {
                trip_id: trip.id.clone(),
                title: Some("Nishiki Market Backup".into()),
                notes: None,
                source_url: None,
                category_id: None,
                price_min_minor: None,
                price_max_minor: None,
                location: Some(loc_backup.clone()),
                pos_x: 100.0,
                pos_y: 0.0,
            })
            .unwrap();

        // Day 1 All-Day: Kyoto Station + unlocated note
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: day1_all_day.clone(),
                title: "Arrive Kyoto Station".into(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: Some(loc_station.clone()),
                travel_mode_override: None,
            })
            .unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: day1_all_day,
                title: "Buy ICOCA Card".into(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: None,
                travel_mode_override: None,
            })
            .unwrap();

        // Day 1 Morning: linked Fushimi Inari (transit override, cached route) + Kiyomizu-dera (uncached fallback)
        service
            .create_linked_entry(CreateLinkedEntryInput {
                section_id: day1_morning.clone(),
                card_id: inari_card.id.clone(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                travel_mode_override: Some(TravelMode::Transit),
            })
            .unwrap();
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: day1_morning,
                title: "Kiyomizu-dera".into(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: Some(loc_kiyomizu.clone()),
                travel_mode_override: None,
            })
            .unwrap();

        // Day 2: single located stop -> 0 legs, no day-travel-pill on Day 2
        service
            .create_standalone_entry(CreateStandaloneEntryInput {
                section_id: day2_all_day,
                title: "Return to Station".into(),
                notes: None,
                price_min_minor: None,
                price_max_minor: None,
                category_id: None,
                location: Some(loc_station.clone()),
                travel_mode_override: None,
            })
            .unwrap();

        // Seed SQLite cache for Station -> Fushimi Inari (Transit)
        let key = RouteCacheKey::from_coords(
            loc_station.latitude,
            loc_station.longitude,
            loc_inari.latitude,
            loc_inari.longitude,
            TravelMode::Transit,
        );
        service.store_cached_route(key, 3_100, 600).unwrap();

        let html = service.export_itinerary_html(&trip.id, true, false).unwrap();

        // Apple Maps links for scheduled entries and backup card
        assert!(html.contains("https://maps.apple.com/?ll=34.985849,135.758767&amp;q=Kyoto%20Station"));
        assert!(html.contains("Shimogyo Ward, Kyoto"));
        assert!(html.contains("https://maps.apple.com/?ll=34.967140,135.772672&amp;q=Fushimi%20Inari"));
        assert!(html.contains("https://maps.apple.com/?ll=35.005011,135.764928&amp;q=Nishiki%20Market"));

        // Cached routed leg (with cross-section "from Arrive Kyoto Station") + straight-line fallback leg
        assert!(html.contains("10 min · 3.1 km"));
        assert!(html.contains("from Arrive Kyoto Station"));
        assert!(html.contains("travel-leg-pill-override"));
        assert!(html.contains("travel-leg-pill-estimate"));

        // Exactly one day-travel-pill (Day 1 has 2 legs; Day 2 resets and has 0 legs)
        assert_eq!(html.matches("class=\"day-travel-pill\"").count(), 1);
        assert!(html.contains("(+1 est.)"));

        // Switch Trip to miles and verify imperial reformatting without re-querying
        service
            .update_trip(UpdateTripInput {
                id: trip.id.clone(),
                title: trip.title.clone(),
                start_date: trip.start_date.clone(),
                day_count: Some(2),
                trim_mode: None,
                currency: None,
                budget_minor: None,
                default_travel_mode: None,
                distance_unit: Some(DistanceUnit::Mi),
            })
            .unwrap();
        let mi_html = service.export_itinerary_html(&trip.id, false, false).unwrap();
        assert!(mi_html.contains("10 min · 1.9 mi"));
    }
}
