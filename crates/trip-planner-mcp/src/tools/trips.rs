use std::collections::{HashMap, HashSet};
use std::path::Path;

use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{json, Number, Value};
use trip_planner_core::itinerary::format_minor_amount;
use trip_planner_core::vault::{
    compute_trip_budget_summary, compute_trip_travel_summaries,
    resolve_effective_entry_category_id, resolve_effective_entry_location,
    resolve_effective_entry_price, schedule_entry_display_title, BudgetRollup, Card,
    CreateTripInput, DayTravelSummary, DistanceUnit, FullTripSnapshot, Group, Location,
    PatchTripInput, RouteCacheKey, RouteEstimate, ScheduleDay, ScheduleEntry, Section,
    TravelMode, TrimDaysMode, Trip,
};

use crate::protocol::{
    deserialize_optional_nullable, parse_tool_args, ToolAnnotations, ToolCallResult,
    ToolDefinition, ToolError,
};

use super::budget::{
    minor_to_json_major, parse_major_number_to_minor, parse_patch_budget, SemanticBudgetSummary,
    SemanticPrice, SemanticRollup,
};
use super::categories::SemanticCategory;
use super::locations::{SemanticDayTravelSummary, SemanticTravelLeg};
use super::{ToolContext, ToolRegistry};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticTripSummary {
    pub id: String,
    pub title: String,
    pub start_date: Option<String>,
    pub day_count: usize,
    pub currency: String,
    pub budget: Option<Value>,
    pub budget_formatted: Option<String>,
    pub default_travel_mode: TravelMode,
    pub distance_unit: DistanceUnit,
    pub created_at: String,
    pub updated_at: String,
}

impl From<Trip> for SemanticTripSummary {
    fn from(trip: Trip) -> Self {
        let budget = trip.budget_minor.map(minor_to_json_major);
        let budget_formatted = trip
            .budget_minor
            .map(|minor| format_minor_amount(minor, &trip.currency));
        Self {
            id: trip.id,
            title: trip.title,
            start_date: trip.start_date,
            day_count: trip.day_count,
            currency: trip.currency,
            budget,
            budget_formatted,
            default_travel_mode: trip.default_travel_mode,
            distance_unit: trip.distance_unit,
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
    #[serde(default)]
    currency: Option<String>,
    #[serde(default)]
    budget: Option<Number>,
    #[serde(default, alias = "defaultTravelMode")]
    default_travel_mode: Option<TravelMode>,
    #[serde(default, alias = "distanceUnit")]
    distance_unit: Option<DistanceUnit>,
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
    #[serde(default)]
    currency: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_nullable")]
    budget: Option<Option<Number>>,
    #[serde(default, alias = "defaultTravelMode")]
    default_travel_mode: Option<TravelMode>,
    #[serde(default, alias = "distanceUnit")]
    distance_unit: Option<DistanceUnit>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticTripView {
    trip: SemanticTripSummary,
    budget_summary: SemanticBudgetSummary,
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
    price: Option<SemanticPrice>,
    location: Option<Location>,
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
    total: SemanticRollup,
    travel_summary: SemanticDayTravelSummary,
    travel_legs: Vec<SemanticTravelLeg>,
    sections: Vec<SemanticSection>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticSection {
    id: String,
    name: String,
    is_default_all_day: bool,
    subtotal: SemanticRollup,
    entries: Vec<SemanticScheduleEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticScheduleEntry {
    id: String,
    card_id: Option<String>,
    title: String,
    notes: Option<String>,
    category_id: Option<String>,
    category_name: Option<String>,
    price: Option<SemanticPrice>,
    is_price_override: bool,
    location: Option<Location>,
    travel_mode_override: Option<TravelMode>,
}

pub fn register(registry: &mut ToolRegistry) {
    registry.register(
        ToolDefinition {
            name: "list_trips",
            description: "List all Trips in the Vault with metadata (ID, title, start date, day count, currency, optional budget, defaultTravelMode, distanceUnit, and timestamps).",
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
            description: "Read a complete coordinate-free semantic view of a Trip: metadata (with currency, budget, defaultTravelMode & distanceUnit), computed budgetSummary (overall total, budget status, per-Category breakdown), Trip-scoped Categories, nested Canvas Groups and Cards (with categoryId/categoryName, price, and location), ungrouped Cards, and day-by-day Schedule (with day totals, travelSummary, travelLegs, Section subtotals, effective entry prices, override flags, resolved categories, effective location, and travelModeOverride).",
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
            description: "Create a new Trip in the Vault with a title, optional ISO start_date (YYYY-MM-DD), optional day_count (defaults to 3), optional 3-letter ISO currency (defaults to CNY), optional major-unit budget spending cap, optional default_travel_mode (driving/transit/walking, defaults to driving), and optional distance_unit (km/mi, defaults to km).",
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
                    },
                    "currency": {
                        "type": "string",
                        "description": "Optional 3-letter ISO currency code (e.g. CNY, USD, EUR, JPY; defaults to CNY)."
                    },
                    "budget": {
                        "type": ["number", "null"],
                        "minimum": 0,
                        "description": "Optional Trip spending cap in major currency units (up to 2 decimal places, e.g. 5000 or 1250.5)."
                    },
                    "default_travel_mode": {
                        "type": "string",
                        "enum": ["driving", "transit", "walking"],
                        "description": "Optional default travel mode for Canvas distances and Schedule Travel Legs (defaults to 'driving')."
                    },
                    "distance_unit": {
                        "type": "string",
                        "enum": ["km", "mi"],
                        "description": "Optional distance display unit ('km' default, or 'mi')."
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
            description: "Update a Trip's title, start_date, day_count, currency, budget (pass budget=null to clear), default_travel_mode (driving/transit/walking), or distance_unit (km/mi). Changing currency updates display labels without converting amounts. When shortening days that contain Schedule Entries, provide trim_mode (move_to_last_day_all_day or delete_entries).",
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
                    },
                    "currency": {
                        "type": "string",
                        "description": "Updated 3-letter ISO currency code (relabels display only, without converting existing numbers)."
                    },
                    "budget": {
                        "type": ["number", "null"],
                        "minimum": 0,
                        "description": "Updated Trip spending cap in major currency units (up to 2 decimals), or null to clear. Omit to keep current budget."
                    },
                    "default_travel_mode": {
                        "type": "string",
                        "enum": ["driving", "transit", "walking"],
                        "description": "Updated default travel mode ('driving', 'transit', or 'walking')."
                    },
                    "distance_unit": {
                        "type": "string",
                        "enum": ["km", "mi"],
                        "description": "Updated distance display unit ('km' or 'mi')."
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
    let cached_routes = ctx.vault.load_schedule_cached_routes_map(
        &snapshot.schedule_days,
        snapshot.trip.default_travel_mode,
    )?;
    let view = build_semantic_trip_view(ctx.vault.vault_root(), snapshot, &cached_routes);
    ToolCallResult::json(&view)
}

fn build_semantic_trip_view(
    vault_root: &Path,
    snapshot: FullTripSnapshot,
    cached_routes: &HashMap<RouteCacheKey, RouteEstimate>,
) -> SemanticTripView {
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

    let budget_summary_core = compute_trip_budget_summary(&snapshot);
    let currency = snapshot.trip.currency.as_str();
    let day_rollups: HashMap<&str, &BudgetRollup> = budget_summary_core
        .days
        .iter()
        .map(|day| (day.day_id.as_str(), &day.rollup))
        .collect();
    let section_rollups: HashMap<&str, &BudgetRollup> = budget_summary_core
        .days
        .iter()
        .flat_map(|day| day.sections.iter())
        .map(|section| (section.section_id.as_str(), &section.rollup))
        .collect();
    let budget_summary = SemanticBudgetSummary::from_summary(&budget_summary_core);

    let mut visited_groups = HashSet::new();
    let root_groups = groups_by_parent
        .get(&None)
        .map(|groups| {
            groups
                .iter()
                .filter_map(|group| {
                    build_semantic_group(
                        vault_root,
                        currency,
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
                        currency,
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

    let travel_summaries = compute_trip_travel_summaries(
        &snapshot.schedule_days,
        snapshot.trip.default_travel_mode,
        cached_routes,
    );
    let day_travel_by_id: HashMap<&str, &DayTravelSummary> = travel_summaries
        .iter()
        .map(|summary| (summary.day_id.as_str(), summary))
        .collect();
    let distance_unit = snapshot.trip.distance_unit;

    let schedule_days = snapshot
        .schedule_days
        .iter()
        .enumerate()
        .map(|(idx, day)| {
            build_semantic_day(
                idx,
                parsed_start,
                day,
                currency,
                distance_unit,
                &category_names_by_id,
                &day_rollups,
                &section_rollups,
                &day_travel_by_id,
            )
        })
        .collect();

    SemanticTripView {
        trip: SemanticTripSummary::from(snapshot.trip),
        budget_summary,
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

#[allow(clippy::too_many_arguments)]
fn build_semantic_group<'a>(
    vault_root: &Path,
    currency: &str,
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
                        currency,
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
                        currency,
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
    currency: &str,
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
    let price =
        SemanticPrice::from_optional_bounds(card.price_min_minor, card.price_max_minor, currency);

    SemanticCard {
        id: card.id.clone(),
        title: card.title.clone(),
        notes: card.notes.clone(),
        source_url: card.source_url.clone(),
        category_id: card.category_id.clone(),
        category_name,
        price,
        location: card.location.clone(),
        has_image: image_path.is_some(),
        image_path,
        image_fit: card.image_fit.clone(),
        scheduled_days: scheduled_days_by_card
            .get(card.id.as_str())
            .cloned()
            .unwrap_or_default(),
    }
}

#[allow(clippy::too_many_arguments)]
fn build_semantic_day(
    idx: usize,
    parsed_start: Option<NaiveDate>,
    day: &ScheduleDay,
    currency: &str,
    distance_unit: DistanceUnit,
    category_names_by_id: &HashMap<&str, &str>,
    day_rollups: &HashMap<&str, &BudgetRollup>,
    section_rollups: &HashMap<&str, &BudgetRollup>,
    day_travel_by_id: &HashMap<&str, &DayTravelSummary>,
) -> SemanticDay {
    let date = parsed_start.map(|start| {
        (start + Duration::days(idx as i64))
            .format("%Y-%m-%d")
            .to_string()
    });
    let empty_rollup = BudgetRollup::default();
    let day_rollup = day_rollups
        .get(day.id.as_str())
        .copied()
        .unwrap_or(&empty_rollup);
    let empty_travel = DayTravelSummary {
        day_id: day.id.clone(),
        leg_count: 0,
        total_distance_meters: 0,
        total_duration_seconds: 0,
        routed_leg_count: 0,
        estimated_leg_count: 0,
        has_estimates: false,
        legs: Vec::new(),
    };
    let day_travel = day_travel_by_id
        .get(day.id.as_str())
        .copied()
        .unwrap_or(&empty_travel);
    let travel_summary = SemanticDayTravelSummary::from_summary(day_travel, distance_unit);
    let travel_legs = day_travel
        .legs
        .iter()
        .map(|leg| SemanticTravelLeg::from_leg(leg, distance_unit))
        .collect();
    SemanticDay {
        day_number: idx + 1,
        date,
        day_id: day.id.clone(),
        total: SemanticRollup::from_rollup(day_rollup, currency),
        travel_summary,
        travel_legs,
        sections: day
            .sections
            .iter()
            .map(|section| {
                build_semantic_section(section, currency, category_names_by_id, section_rollups)
            })
            .collect(),
    }
}

fn build_semantic_section(
    section: &Section,
    currency: &str,
    category_names_by_id: &HashMap<&str, &str>,
    section_rollups: &HashMap<&str, &BudgetRollup>,
) -> SemanticSection {
    let empty_rollup = BudgetRollup::default();
    let section_rollup = section_rollups
        .get(section.id.as_str())
        .copied()
        .unwrap_or(&empty_rollup);
    SemanticSection {
        id: section.id.clone(),
        name: section.name.clone(),
        is_default_all_day: section.is_default_all_day,
        subtotal: SemanticRollup::from_rollup(section_rollup, currency),
        entries: section
            .entries
            .iter()
            .map(|entry| build_semantic_entry(entry, currency, category_names_by_id))
            .collect(),
    }
}

fn build_semantic_entry(
    entry: &ScheduleEntry,
    currency: &str,
    category_names_by_id: &HashMap<&str, &str>,
) -> SemanticScheduleEntry {
    let effective_category_id = resolve_effective_entry_category_id(entry);
    let category_name = effective_category_id
        .and_then(|cid| category_names_by_id.get(cid).copied())
        .map(str::to_string);
    let effective_price = resolve_effective_entry_price(entry);
    let price = effective_price
        .range
        .map(|range| SemanticPrice::from_range(range, currency));

    SemanticScheduleEntry {
        id: entry.id.clone(),
        card_id: entry.card_id.clone(),
        title: schedule_entry_display_title(entry).to_string(),
        notes: entry.notes.clone(),
        category_id: effective_category_id.map(str::to_string),
        category_name,
        price,
        is_price_override: effective_price.is_override,
        location: resolve_effective_entry_location(entry).cloned(),
        travel_mode_override: entry.travel_mode_override,
    }
}

fn handle_create_trip(ctx: &ToolContext<'_>, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: CreateTripArgs = parse_tool_args(arguments)?;
    let budget_minor = args
        .budget
        .as_ref()
        .map(|num| parse_major_number_to_minor(num, "budget"))
        .transpose()?;
    let trip = ctx.vault.create_trip(CreateTripInput {
        title: args.title,
        start_date: args.start_date,
        day_count: args.day_count,
        currency: args.currency,
        budget_minor,
        default_travel_mode: args.default_travel_mode,
        distance_unit: args.distance_unit,
    })?;
    ToolCallResult::json(&json!({ "trip": SemanticTripSummary::from(trip) }))
}

fn handle_update_trip(ctx: &ToolContext<'_>, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: UpdateTripArgs = parse_tool_args(arguments)?;
    let budget_minor = parse_patch_budget(args.budget.as_ref().map(|opt| opt.as_ref()))?;
    let updated = ctx.vault.patch_trip(PatchTripInput {
        id: args.trip_id,
        title: args.title,
        start_date: args.start_date,
        day_count: args.day_count,
        trim_mode: args.trim_mode,
        currency: args.currency,
        budget_minor,
        default_travel_mode: args.default_travel_mode,
        distance_unit: args.distance_unit,
    })?;
    ToolCallResult::json(&json!({ "trip": SemanticTripSummary::from(updated) }))
}
