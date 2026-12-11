use std::collections::{HashMap, HashSet};
use std::path::Path;

use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use trip_planner_core::vault::{
    schedule_entry_display_title, Card, CreateTripInput, FullTripSnapshot, Group, PatchTripInput,
    ScheduleDay, ScheduleEntry, Section, TrimDaysMode, Trip,
};

use crate::protocol::{
    deserialize_optional_nullable, parse_tool_args, ToolAnnotations, ToolCallResult,
    ToolDefinition, ToolError,
};

use super::categories::SemanticCategory;
use super::{ToolContext, ToolRegistry};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticTripSummary {
    pub id: String,
    pub title: String,
    pub start_date: Option<String>,
    pub day_count: usize,
    pub created_at: String,
    pub updated_at: String,
}

impl From<Trip> for SemanticTripSummary {
    fn from(trip: Trip) -> Self {
        Self {
            id: trip.id,
            title: trip.title,
            start_date: trip.start_date,
            day_count: trip.day_count,
            created_at: trip.created_at,
            updated_at: trip.updated_at,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct EmptyArgs {}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GetTripArgs {
    trip_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateTripArgs {
    title: String,
    #[serde(default)]
    start_date: Option<String>,
    #[serde(default)]
    day_count: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateTripArgs {
    trip_id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_nullable")]
    start_date: Option<Option<String>>,
    #[serde(default)]
    day_count: Option<usize>,
    #[serde(default)]
    trim_mode: Option<TrimDaysMode>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticTripView {
    trip: SemanticTripSummary,
    categories: Vec<SemanticCategory>,
    canvas: SemanticCanvasView,
    schedule: SemanticScheduleView,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticCanvasView {
    groups: Vec<SemanticGroup>,
    ungrouped_cards: Vec<SemanticCard>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticGroup {
    id: String,
    title: String,
    color: String,
    cards: Vec<SemanticCard>,
    subgroups: Vec<SemanticGroup>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticCard {
    id: String,
    title: Option<String>,
    notes: Option<String>,
    source_url: Option<String>,
    category_id: Option<String>,
    category_name: Option<String>,
    has_image: bool,
    image_path: Option<String>,
    image_fit: String,
    scheduled_days: Vec<usize>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticScheduleView {
    days: Vec<SemanticDay>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticDay {
    day_number: usize,
    date: Option<String>,
    day_id: String,
    sections: Vec<SemanticSection>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticSection {
    id: String,
    name: String,
    is_default_all_day: bool,
    entries: Vec<SemanticScheduleEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticScheduleEntry {
    id: String,
    card_id: Option<String>,
    title: String,
    notes: Option<String>,
}

pub fn register(registry: &mut ToolRegistry) {
    registry.register(
        ToolDefinition {
            name: "list_trips",
            description: "List all Trips in the Vault with metadata (ID, title, start date, day count, and timestamps).",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::read_only("List Trips"),
        },
        handle_list_trips,
    );

    registry.register(
        ToolDefinition {
            name: "get_trip",
            description: "Read a complete coordinate-free semantic view of a Trip: metadata, Trip-scoped Categories, nested Canvas Groups and Cards (with categoryId/categoryName), ungrouped Cards, and day-by-day Schedule.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "trip_id": {
                        "type": "string",
                        "description": "ID of the Trip to inspect."
                    }
                },
                "required": ["trip_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::read_only("Get Trip"),
        },
        handle_get_trip,
    );

    registry.register(
        ToolDefinition {
            name: "create_trip",
            description: "Create a new Trip in the Vault with a title, optional ISO start_date (YYYY-MM-DD), and optional day_count (defaults to 3).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "title": {
                        "type": "string",
                        "description": "Title of the new Trip."
                    },
                    "start_date": {
                        "type": ["string", "null"],
                        "description": "Optional ISO start date (YYYY-MM-DD)."
                    },
                    "day_count": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "Optional number of days (defaults to 3)."
                    }
                },
                "required": ["title"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::confirmation_required("Create Trip"),
        },
        handle_create_trip,
    );

    registry.register(
        ToolDefinition {
            name: "update_trip",
            description: "Update a Trip's title, start_date, or day_count. When shortening days that contain Schedule Entries, provide trim_mode (move_to_last_day_all_day or delete_entries).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "trip_id": {
                        "type": "string",
                        "description": "ID of the Trip to update."
                    },
                    "title": {
                        "type": "string",
                        "description": "Updated Trip title. Omit to keep the current title."
                    },
                    "start_date": {
                        "type": ["string", "null"],
                        "description": "Updated ISO start date (YYYY-MM-DD), or null/empty to clear. Omit to keep the current start_date."
                    },
                    "day_count": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "Updated number of days in the Schedule."
                    },
                    "trim_mode": {
                        "type": "string",
                        "enum": ["move_to_last_day_all_day", "delete_entries"],
                        "description": "Required when reducing day_count removes days containing Schedule Entries."
                    }
                },
                "required": ["trip_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Update Trip", true),
        },
        handle_update_trip,
    );
}

fn handle_list_trips(ctx: &ToolContext<'_>, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let _args: EmptyArgs = parse_tool_args(arguments)?;
    let trips: Vec<SemanticTripSummary> = ctx
        .vault
        .list_trips()?
        .into_iter()
        .map(SemanticTripSummary::from)
        .collect();
    ToolCallResult::json(&json!({ "trips": trips }))
}

fn handle_get_trip(ctx: &ToolContext<'_>, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: GetTripArgs = parse_tool_args(arguments)?;
    let snapshot = ctx.vault.load_full_trip_snapshot(&args.trip_id)?;
    let view = build_semantic_trip_view(ctx.vault.vault_root(), snapshot);
    ToolCallResult::json(&view)
}

fn build_semantic_trip_view(vault_root: &Path, snapshot: FullTripSnapshot) -> SemanticTripView {
    let mut scheduled_days_by_card: HashMap<&str, Vec<usize>> = HashMap::new();
    for (idx, day) in snapshot.schedule_days.iter().enumerate() {
        let day_number = idx + 1;
        for section in &day.sections {
            for entry in &section.entries {
                if let Some(card_id) = entry.card_id.as_deref() {
                    let days = scheduled_days_by_card.entry(card_id).or_default();
                    if days.last().copied() != Some(day_number) {
                        days.push(day_number);
                    }
                }
            }
        }
    }

    let mut cards_by_group: HashMap<Option<&str>, Vec<&Card>> = HashMap::new();
    for card in &snapshot.cards {
        cards_by_group
            .entry(card.group_id.as_deref())
            .or_default()
            .push(card);
    }
    for bucket in cards_by_group.values_mut() {
        bucket.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    let mut groups_by_parent: HashMap<Option<&str>, Vec<&Group>> = HashMap::new();
    for group in &snapshot.groups {
        groups_by_parent
            .entry(group.parent_group_id.as_deref())
            .or_default()
            .push(group);
    }
    for bucket in groups_by_parent.values_mut() {
        bucket.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    let categories: Vec<SemanticCategory> = snapshot
        .categories
        .iter()
        .map(SemanticCategory::from)
        .collect();
    let category_names_by_id: HashMap<&str, &str> = snapshot
        .categories
        .iter()
        .map(|cat| (cat.id.as_str(), cat.name.as_str()))
        .collect();

    let mut visited_groups = HashSet::new();
    let root_groups = groups_by_parent
        .get(&None)
        .map(|groups| {
            groups
                .iter()
                .filter_map(|group| {
                    build_semantic_group(
                        vault_root,
                        group,
                        &groups_by_parent,
                        &cards_by_group,
                        &category_names_by_id,
                        &scheduled_days_by_card,
                        &mut visited_groups,
                    )
                })
                .collect()
        })
        .unwrap_or_default();

    let ungrouped_cards = cards_by_group
        .get(&None)
        .map(|cards| {
            cards
                .iter()
                .map(|card| {
                    build_semantic_card(
                        vault_root,
                        card,
                        &category_names_by_id,
                        &scheduled_days_by_card,
                    )
                })
                .collect()
        })
        .unwrap_or_default();

    let parsed_start = snapshot
        .trip
        .start_date
        .as_deref()
        .and_then(|raw| NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").ok());

    let schedule_days = snapshot
        .schedule_days
        .iter()
        .enumerate()
        .map(|(idx, day)| build_semantic_day(idx, parsed_start, day))
        .collect();

    SemanticTripView {
        trip: SemanticTripSummary::from(snapshot.trip),
        categories,
        canvas: SemanticCanvasView {
            groups: root_groups,
            ungrouped_cards,
        },
        schedule: SemanticScheduleView {
            days: schedule_days,
        },
    }
}

fn build_semantic_group<'a>(
    vault_root: &Path,
    group: &'a Group,
    groups_by_parent: &HashMap<Option<&'a str>, Vec<&'a Group>>,
    cards_by_group: &HashMap<Option<&'a str>, Vec<&'a Card>>,
    category_names_by_id: &HashMap<&'a str, &'a str>,
    scheduled_days_by_card: &HashMap<&'a str, Vec<usize>>,
    visited: &mut HashSet<&'a str>,
) -> Option<SemanticGroup> {
    if !visited.insert(group.id.as_str()) {
        return None;
    }

    let cards = cards_by_group
        .get(&Some(group.id.as_str()))
        .map(|list| {
            list.iter()
                .map(|card| {
                    build_semantic_card(
                        vault_root,
                        card,
                        category_names_by_id,
                        scheduled_days_by_card,
                    )
                })
                .collect()
        })
        .unwrap_or_default();

    let subgroups = groups_by_parent
        .get(&Some(group.id.as_str()))
        .map(|children| {
            children
                .iter()
                .filter_map(|child| {
                    build_semantic_group(
                        vault_root,
                        child,
                        groups_by_parent,
                        cards_by_group,
                        category_names_by_id,
                        scheduled_days_by_card,
                        visited,
                    )
                })
                .collect()
        })
        .unwrap_or_default();

    Some(SemanticGroup {
        id: group.id.clone(),
        title: group.title.clone(),
        color: group.color.clone(),
        cards,
        subgroups,
    })
}

fn build_semantic_card(
    vault_root: &Path,
    card: &Card,
    category_names_by_id: &HashMap<&str, &str>,
    scheduled_days_by_card: &HashMap<&str, Vec<usize>>,
) -> SemanticCard {
    let image_path = card
        .image_path
        .as_deref()
        .map(|rel| vault_root.join(rel).to_string_lossy().into_owned());
    let category_name = card
        .category_id
        .as_deref()
        .and_then(|cid| category_names_by_id.get(cid).copied())
        .map(str::to_string);

    SemanticCard {
        id: card.id.clone(),
        title: card.title.clone(),
        notes: card.notes.clone(),
        source_url: card.source_url.clone(),
        category_id: card.category_id.clone(),
        category_name,
        has_image: image_path.is_some(),
        image_path,
        image_fit: card.image_fit.clone(),
        scheduled_days: scheduled_days_by_card
            .get(card.id.as_str())
            .cloned()
            .unwrap_or_default(),
    }
}

fn build_semantic_day(
    idx: usize,
    parsed_start: Option<NaiveDate>,
    day: &ScheduleDay,
) -> SemanticDay {
    let date = parsed_start.map(|start| {
        (start + Duration::days(idx as i64))
            .format("%Y-%m-%d")
            .to_string()
    });
    SemanticDay {
        day_number: idx + 1,
        date,
        day_id: day.id.clone(),
        sections: day.sections.iter().map(build_semantic_section).collect(),
    }
}

fn build_semantic_section(section: &Section) -> SemanticSection {
    SemanticSection {
        id: section.id.clone(),
        name: section.name.clone(),
        is_default_all_day: section.is_default_all_day,
        entries: section.entries.iter().map(build_semantic_entry).collect(),
    }
}

fn build_semantic_entry(entry: &ScheduleEntry) -> SemanticScheduleEntry {
    SemanticScheduleEntry {
        id: entry.id.clone(),
        card_id: entry.card_id.clone(),
        title: schedule_entry_display_title(entry).to_string(),
        notes: entry.notes.clone(),
    }
}

fn handle_create_trip(ctx: &ToolContext<'_>, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: CreateTripArgs = parse_tool_args(arguments)?;
    let trip = ctx.vault.create_trip(CreateTripInput {
        title: args.title,
        start_date: args.start_date,
        day_count: args.day_count,
    })?;
    ToolCallResult::json(&json!({ "trip": SemanticTripSummary::from(trip) }))
}

fn handle_update_trip(ctx: &ToolContext<'_>, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: UpdateTripArgs = parse_tool_args(arguments)?;
    let updated = ctx.vault.patch_trip(PatchTripInput {
        id: args.trip_id,
        title: args.title,
        start_date: args.start_date,
        day_count: args.day_count,
        trim_mode: args.trim_mode,
    })?;
    ToolCallResult::json(&json!({ "trip": SemanticTripSummary::from(updated) }))
}
