use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::{json, Number, Value};
use trip_planner_core::vault::{
    resolve_effective_entry_category_id, resolve_effective_entry_location,
    resolve_effective_entry_price, schedule_entry_display_title, BatchScheduleEntryInput,
    BatchScheduleEntryKind, CreatedSectionSummary, Location, MoveScheduleEntrySemanticInput,
    PatchScheduleEntryInput, ResolvedScheduleEntry, ScheduleDayTarget, ScheduleSectionTarget,
    Section, SemanticMoveScheduleEntryTarget, TravelMode,
};

use crate::protocol::{
    deserialize_optional_nullable, parse_tool_args, ToolAnnotations, ToolCallResult,
    ToolDefinition, ToolError,
};

use super::budget::{
    parse_create_price_bounds, parse_patch_price_bounds, resolve_trip_currency_for_day,
    SemanticPrice,
};
use super::locations::{location_input_schema, travel_mode_schema};
use super::{ToolContext, ToolRegistry};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AddScheduleEntriesArgs {
    #[serde(default)]
    trip_id: Option<String>,
    entries: Vec<AddScheduleEntryItemArgs>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AddScheduleEntryItemArgs {
    #[serde(default)]
    trip_id: Option<String>,
    #[serde(default)]
    section_id: Option<String>,
    #[serde(default)]
    day_number: Option<usize>,
    #[serde(default)]
    section_name: Option<String>,
    #[serde(default)]
    card_id: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default, alias = "priceMin")]
    price_min: Option<Number>,
    #[serde(default, alias = "priceMax")]
    price_max: Option<Number>,
    #[serde(default, alias = "categoryId")]
    category_id: Option<String>,
    #[serde(default)]
    location: Option<Location>,
    #[serde(default, alias = "travelModeOverride")]
    travel_mode_override: Option<TravelMode>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateScheduleEntryArgs {
    entry_id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_optional_nullable")]
    notes: Option<Option<String>>,
    #[serde(
        default,
        alias = "priceMin",
        deserialize_with = "deserialize_optional_nullable"
    )]
    price_min: Option<Option<Number>>,
    #[serde(
        default,
        alias = "priceMax",
        deserialize_with = "deserialize_optional_nullable"
    )]
    price_max: Option<Option<Number>>,
    #[serde(
        default,
        alias = "categoryId",
        deserialize_with = "deserialize_optional_nullable"
    )]
    category_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_nullable")]
    location: Option<Option<Location>>,
    #[serde(
        default,
        alias = "travelModeOverride",
        deserialize_with = "deserialize_optional_nullable"
    )]
    travel_mode_override: Option<Option<TravelMode>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveScheduleEntryArgs {
    entry_id: String,
    #[serde(default)]
    trip_id: Option<String>,
    #[serde(default)]
    section_id: Option<String>,
    #[serde(default)]
    day_number: Option<usize>,
    #[serde(default)]
    section_name: Option<String>,
    #[serde(default)]
    target_index: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteScheduleEntryArgs {
    entry_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateSectionArgs {
    #[serde(default)]
    day_id: Option<String>,
    #[serde(default)]
    trip_id: Option<String>,
    #[serde(default)]
    day_number: Option<usize>,
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RenameSectionArgs {
    section_id: String,
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReorderSectionsArgs {
    #[serde(default)]
    day_id: Option<String>,
    #[serde(default)]
    trip_id: Option<String>,
    #[serde(default)]
    day_number: Option<usize>,
    section_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteSectionArgs {
    section_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReorderDaysArgs {
    trip_id: String,
    day_ids: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportItineraryHtmlArgs {
    trip_id: String,
    #[serde(default)]
    output_path: Option<String>,
    #[serde(default)]
    include_backup_ideas: Option<bool>,
    #[serde(default, alias = "includeBudget")]
    include_budget: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticSectionBriefEntry {
    id: String,
    card_id: Option<String>,
    title: String,
    notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticSectionResult {
    id: String,
    day_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    day_number: Option<usize>,
    name: String,
    is_default_all_day: bool,
    entries: Vec<SemanticSectionBriefEntry>,
}

impl SemanticSectionResult {
    fn from_section(section: Section, day_number: Option<usize>) -> Self {
        let entries = section
            .entries
            .into_iter()
            .map(|entry| {
                let title = schedule_entry_display_title(&entry).to_string();
                SemanticSectionBriefEntry {
                    id: entry.id,
                    card_id: entry.card_id,
                    title,
                    notes: entry.notes,
                }
            })
            .collect();
        Self {
            id: section.id,
            day_id: section.day_id,
            day_number,
            name: section.name,
            is_default_all_day: section.is_default_all_day,
            entries,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticDaySummary {
    day_number: usize,
    date: Option<String>,
    day_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticScheduleEntryResult {
    id: String,
    section_id: String,
    day_id: String,
    day_number: usize,
    section_name: String,
    card_id: Option<String>,
    title: String,
    notes: Option<String>,
    category_id: Option<String>,
    price: Option<SemanticPrice>,
    is_price_override: bool,
    location: Option<Location>,
    travel_mode_override: Option<TravelMode>,
    sort_order: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticCreatedSection {
    id: String,
    day_id: String,
    day_number: usize,
    name: String,
}

impl SemanticScheduleEntryResult {
    fn from_resolved(resolved: ResolvedScheduleEntry, currency: &str) -> Self {
        let title = schedule_entry_display_title(&resolved.entry).to_string();
        let category_id = resolve_effective_entry_category_id(&resolved.entry).map(str::to_string);
        let effective_price = resolve_effective_entry_price(&resolved.entry);
        let price = effective_price
            .range
            .map(|range| SemanticPrice::from_range(range, currency));
        let location = resolve_effective_entry_location(&resolved.entry).cloned();
        let travel_mode_override = resolved.entry.travel_mode_override;
        Self {
            id: resolved.entry.id,
            section_id: resolved.entry.section_id,
            day_id: resolved.day_id,
            day_number: resolved.day_number,
            section_name: resolved.section_name,
            card_id: resolved.entry.card_id,
            title,
            notes: resolved.entry.notes,
            category_id,
            price,
            is_price_override: effective_price.is_override,
            location,
            travel_mode_override,
            sort_order: resolved.entry.sort_order,
        }
    }
}

impl From<CreatedSectionSummary> for SemanticCreatedSection {
    fn from(created: CreatedSectionSummary) -> Self {
        Self {
            id: created.id,
            day_id: created.day_id,
            day_number: created.day_number,
            name: created.name,
        }
    }
}

pub fn register(registry: &mut ToolRegistry) {
    registry.register(
        ToolDefinition {
            name: "add_schedule_entries",
            description: "Atomically add one or more Card-linked or standalone Schedule Entries in a single transaction. Each entry targets either a direct section_id or a semantic day_number (1-based) plus optional section_name (defaults to All-Day, matches existing Sections case-insensitively, and auto-creates missing custom Sections).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "trip_id": {
                        "type": "string",
                        "description": "Trip ID used for semantic day_number targeting (and optional validation when using section_id)."
                    },
                    "entries": {
                        "type": "array",
                        "minItems": 1,
                        "description": "Ordered list of Schedule Entries to create atomically.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "trip_id": {
                                    "type": "string",
                                    "description": "Optional per-entry Trip ID override when top-level trip_id is omitted."
                                },
                                "section_id": {
                                    "type": "string",
                                    "description": "Direct target Section ID (mutually exclusive with day_number/section_name)."
                                },
                                "day_number": {
                                    "type": "integer",
                                    "minimum": 1,
                                    "description": "1-based Day number within the Trip (mutually exclusive with section_id)."
                                },
                                "section_name": {
                                    "type": "string",
                                    "description": "Optional Section name on day_number (defaults to All-Day; case-insensitive match; auto-created if missing)."
                                },
                                "card_id": {
                                    "type": "string",
                                    "description": "ID of an existing Card in the same Trip to link (mutually exclusive with title)."
                                },
                                "title": {
                                    "type": "string",
                                    "description": "Title for a standalone Schedule Entry (mutually exclusive with card_id)."
                                },
                                "notes": {
                                    "type": ["string", "null"],
                                    "description": "Optional notes for this Schedule Entry."
                                },
                                "price_min": {
                                    "type": ["number", "null"],
                                    "minimum": 0,
                                    "description": "Optional minimum Price in major currency units (standalone entry Price or linked entry Price override; supplying price_min alone sets exact min == max)."
                                },
                                "price_max": {
                                    "type": ["number", "null"],
                                    "minimum": 0,
                                    "description": "Optional maximum Price in major currency units (requires price_min and must be >= price_min)."
                                },
                                "category_id": {
                                    "type": ["string", "null"],
                                    "description": "Optional Category ID belonging to the same Trip (standalone Schedule Entries only; rejected on Card-linked entries)."
                                },
                                "location": location_input_schema(true),
                                "travel_mode_override": travel_mode_schema(true)
                            },
                            "additionalProperties": false
                        }
                    }
                },
                "required": ["entries"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Add Schedule Entries", false),
        },
        handle_add_schedule_entries,
    );

    registry.register(
        ToolDefinition {
            name: "update_schedule_entry",
            description: "Update a Schedule Entry's title (standalone entries only), notes, price_min/price_max (major currency units; pass price_min=null to clear standalone Price or reset linked entry override back to inherit), category_id (standalone entries only; pass null to clear), location (standalone entries only; pass null to clear; rejected on linked entries), and/or travel_mode_override (driving/transit/walking or null to use Trip default). Omitted fields keep their current values.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "entry_id": {
                        "type": "string",
                        "description": "ID of the Schedule Entry to update."
                    },
                    "title": {
                        "type": "string",
                        "description": "Updated title for a standalone Schedule Entry. Not allowed for Card-linked entries."
                    },
                    "notes": {
                        "type": ["string", "null"],
                        "description": "Updated notes for the Schedule Entry, or null to clear."
                    },
                    "price_min": {
                        "type": ["number", "null"],
                        "minimum": 0,
                        "description": "Updated minimum Price in major currency units (up to 2 decimals), or null to clear Price (resets linked entry override to inherit Card Price). Supplying price_min alone sets exact Price (min == max)."
                    },
                    "price_max": {
                        "type": ["number", "null"],
                        "minimum": 0,
                        "description": "Updated maximum Price in major currency units (requires price_min and must be >= price_min)."
                    },
                    "category_id": {
                        "type": ["string", "null"],
                        "description": "Updated Category ID for a standalone Schedule Entry, or null to clear. Rejected on Card-linked entries."
                    },
                    "location": location_input_schema(true),
                    "travel_mode_override": travel_mode_schema(true)
                },
                "required": ["entry_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Update Schedule Entry", true),
        },
        handle_update_schedule_entry,
    );

    registry.register(
        ToolDefinition {
            name: "move_schedule_entry",
            description: "Move or reorder a Schedule Entry into a target Section within the same Trip, specified either by direct section_id or semantically by 1-based day_number plus optional section_name (defaults to All-Day, case-insensitive match, auto-creates missing custom Sections).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "entry_id": {
                        "type": "string",
                        "description": "ID of the Schedule Entry to move."
                    },
                    "trip_id": {
                        "type": "string",
                        "description": "Optional Trip ID sanity check."
                    },
                    "section_id": {
                        "type": "string",
                        "description": "Direct target Section ID (mutually exclusive with day_number/section_name)."
                    },
                    "day_number": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "1-based target Day number within the entry's Trip (mutually exclusive with section_id)."
                    },
                    "section_name": {
                        "type": "string",
                        "description": "Optional target Section name on day_number (defaults to All-Day; auto-created if missing)."
                    },
                    "target_index": {
                        "type": "integer",
                        "minimum": 0,
                        "description": "Optional 0-based insertion index within the target Section (defaults to appending at the end)."
                    }
                },
                "required": ["entry_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Move Schedule Entry", true),
        },
        handle_move_schedule_entry,
    );

    registry.register(
        ToolDefinition {
            name: "delete_schedule_entry",
            description: "Delete a Schedule Entry from its Section without deleting any linked Card on the Canvas.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "entry_id": {
                        "type": "string",
                        "description": "ID of the Schedule Entry to delete."
                    }
                },
                "required": ["entry_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::confirmation_required("Delete Schedule Entry"),
        },
        handle_delete_schedule_entry,
    );

    registry.register(
        ToolDefinition {
            name: "create_section",
            description: "Create a custom Section on a Schedule Day, specified either by day_id or by trip_id + 1-based day_number. Rejects empty or duplicate (case-insensitive) Section names on the same day.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "day_id": {
                        "type": "string",
                        "description": "Direct Day ID (mutually exclusive with trip_id/day_number)."
                    },
                    "trip_id": {
                        "type": "string",
                        "description": "Trip ID when targeting by 1-based day_number."
                    },
                    "day_number": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "1-based Day number within trip_id (mutually exclusive with day_id)."
                    },
                    "name": {
                        "type": "string",
                        "description": "Name of the new custom Section (e.g., Morning, Lunch, Dinner)."
                    }
                },
                "required": ["name"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Create Section", false),
        },
        handle_create_section,
    );

    registry.register(
        ToolDefinition {
            name: "rename_section",
            description: "Rename a custom Section. The default All-Day Section cannot be renamed, and duplicate case-insensitive names on the same day are rejected.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "section_id": {
                        "type": "string",
                        "description": "ID of the custom Section to rename."
                    },
                    "name": {
                        "type": "string",
                        "description": "New name for the Section."
                    }
                },
                "required": ["section_id", "name"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Rename Section", true),
        },
        handle_rename_section,
    );

    registry.register(
        ToolDefinition {
            name: "reorder_sections",
            description: "Reorder all Sections on a Day (specified by day_id or trip_id + 1-based day_number). section_ids must include every Section on that Day, with the default All-Day Section first.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "day_id": {
                        "type": "string",
                        "description": "Direct Day ID (mutually exclusive with trip_id/day_number)."
                    },
                    "trip_id": {
                        "type": "string",
                        "description": "Trip ID when targeting by 1-based day_number."
                    },
                    "day_number": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "1-based Day number within trip_id (mutually exclusive with day_id)."
                    },
                    "section_ids": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Complete ordered list of Section IDs for the Day, starting with the default All-Day Section."
                    }
                },
                "required": ["section_ids"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Reorder Sections", true),
        },
        handle_reorder_sections,
    );

    registry.register(
        ToolDefinition {
            name: "delete_section",
            description: "Delete a custom Section and rescue all of its Schedule Entries into that Day's default All-Day Section. The default All-Day Section cannot be deleted.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "section_id": {
                        "type": "string",
                        "description": "ID of the custom Section to delete."
                    }
                },
                "required": ["section_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::confirmation_required("Delete Section"),
        },
        handle_delete_section,
    );

    registry.register(
        ToolDefinition {
            name: "reorder_days",
            description: "Reorder all Days of a Trip atomically. day_ids must include every Day ID belonging to the Trip with no duplicates.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "trip_id": {
                        "type": "string",
                        "description": "ID of the Trip whose Days are being reordered."
                    },
                    "day_ids": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Complete ordered list of Day IDs for the Trip."
                    }
                },
                "required": ["trip_id", "day_ids"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Reorder Days", true),
        },
        handle_reorder_days,
    );

    registry.register(
        ToolDefinition {
            name: "export_itinerary_html",
            description: "Generate a self-contained offline HTML Itinerary for a Trip and write it directly to a local file path (explicit output_path or ~/Downloads/<trip-slug>-itinerary.html). Returns the saved path and bytesWritten instead of raw HTML.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "trip_id": {
                        "type": "string",
                        "description": "ID of the Trip to export."
                    },
                    "output_path": {
                        "type": ["string", "null"],
                        "description": "Optional local file path to write the HTML Itinerary to. Defaults to ~/Downloads/<trip-slug>-itinerary.html."
                    },
                    "include_backup_ideas": {
                        "type": "boolean",
                        "description": "Whether to include unscheduled Canvas Cards as a Backup Ideas appendix (defaults to false)."
                    },
                    "include_budget": {
                        "type": "boolean",
                        "description": "Whether to include Prices, Section subtotals, day totals, overall Schedule total, Budget summary, and per-Category breakdown (defaults to false)."
                    }
                },
                "required": ["trip_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Export Itinerary HTML", true),
        },
        handle_export_itinerary_html,
    );
}

fn handle_add_schedule_entries(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: AddScheduleEntriesArgs = parse_tool_args(arguments)?;
    if args.entries.is_empty() {
        return Err(ToolError::InvalidParams(
            "entries must contain at least one Schedule Entry".into(),
        ));
    }

    let mut batch_items = Vec::with_capacity(args.entries.len());
    for (idx, item) in args.entries.into_iter().enumerate() {
        let effective_trip_id = match (&args.trip_id, item.trip_id) {
            (Some(top), Some(per_item)) if top != &per_item => {
                return Err(ToolError::InvalidParams(format!(
                    "Entry #{}: item trip_id does not match top-level trip_id",
                    idx + 1
                )));
            }
            (Some(top), _) => Some(top.clone()),
            (None, per_item) => per_item,
        };

        let target = match (item.section_id, item.day_number, item.section_name) {
            (Some(_), Some(_), _) | (Some(_), _, Some(_)) => {
                return Err(ToolError::InvalidParams(format!(
                    "Entry #{}: specify either section_id or day_number (with optional section_name), not both",
                    idx + 1
                )));
            }
            (Some(section_id), None, None) => ScheduleSectionTarget::SectionId {
                section_id,
                expected_trip_id: effective_trip_id,
            },
            (None, Some(day_number), section_name) => {
                let trip_id = effective_trip_id.ok_or_else(|| {
                    ToolError::InvalidParams(format!(
                        "Entry #{}: trip_id is required when targeting by day_number",
                        idx + 1
                    ))
                })?;
                ScheduleSectionTarget::DaySection {
                    trip_id,
                    day_number,
                    section_name,
                }
            }
            (None, None, _) => {
                return Err(ToolError::InvalidParams(format!(
                    "Entry #{}: specify either section_id or day_number",
                    idx + 1
                )));
            }
        };

        let kind = match (item.card_id, item.title) {
            (Some(_), Some(_)) => {
                return Err(ToolError::InvalidParams(format!(
                    "Entry #{}: specify either card_id (linked entry) or title (standalone entry), not both",
                    idx + 1
                )));
            }
            (Some(card_id), None) => BatchScheduleEntryKind::Linked { card_id },
            (None, Some(title)) => BatchScheduleEntryKind::Standalone { title },
            (None, None) => {
                return Err(ToolError::InvalidParams(format!(
                    "Entry #{}: specify either card_id (linked entry) or title (standalone entry)",
                    idx + 1
                )));
            }
        };

        let (price_min_minor, price_max_minor) =
            parse_create_price_bounds(item.price_min.as_ref(), item.price_max.as_ref()).map_err(
                |err| ToolError::InvalidParams(format!("Entry #{}: {}", idx + 1, err.message())),
            )?;

        batch_items.push(BatchScheduleEntryInput {
            target,
            kind,
            notes: item.notes,
            price_min_minor,
            price_max_minor,
            category_id: item.category_id,
            location: item.location,
            travel_mode_override: item.travel_mode_override,
        });
    }

    let result = ctx.vault.add_schedule_entries_batch(batch_items)?;
    let currency = result
        .entries
        .first()
        .map(|first| {
            let trip_hint = args
                .trip_id
                .as_deref()
                .or_else(|| first.entry.linked_card.as_ref().map(|c| c.trip_id.as_str()));
            resolve_trip_currency_for_day(ctx.vault, trip_hint, &first.day_id)
        })
        .unwrap_or_else(|| trip_planner_core::vault::DEFAULT_TRIP_CURRENCY.to_string());
    let entries: Vec<SemanticScheduleEntryResult> = result
        .entries
        .into_iter()
        .map(|resolved| SemanticScheduleEntryResult::from_resolved(resolved, &currency))
        .collect();
    let created_sections: Vec<SemanticCreatedSection> = result
        .created_sections
        .into_iter()
        .map(SemanticCreatedSection::from)
        .collect();

    ToolCallResult::json(&json!({
        "entries": entries,
        "createdSections": created_sections
    }))
}

fn handle_update_schedule_entry(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: UpdateScheduleEntryArgs = parse_tool_args(arguments)?;
    let (price_min_minor, price_max_minor) = parse_patch_price_bounds(
        args.price_min.as_ref().map(|opt| opt.as_ref()),
        args.price_max.as_ref().map(|opt| opt.as_ref()),
    )?;
    let updated = ctx.vault.patch_schedule_entry(PatchScheduleEntryInput {
        id: args.entry_id,
        title: args.title,
        notes: args.notes,
        price_min_minor,
        price_max_minor,
        category_id: args.category_id,
        location: args.location,
        travel_mode_override: args.travel_mode_override,
    })?;
    let trip_hint = updated
        .entry
        .linked_card
        .as_ref()
        .map(|c| c.trip_id.as_str());
    let currency = resolve_trip_currency_for_day(ctx.vault, trip_hint, &updated.day_id);
    ToolCallResult::json(&json!({
        "entry": SemanticScheduleEntryResult::from_resolved(updated, &currency)
    }))
}

fn handle_move_schedule_entry(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: MoveScheduleEntryArgs = parse_tool_args(arguments)?;
    let target = match (args.section_id, args.day_number, args.section_name) {
        (Some(_), Some(_), _) | (Some(_), _, Some(_)) => {
            return Err(ToolError::InvalidParams(
                "Specify either section_id or day_number (with optional section_name), not both"
                    .into(),
            ));
        }
        (Some(section_id), None, None) => SemanticMoveScheduleEntryTarget::SectionId(section_id),
        (None, Some(day_number), section_name) => SemanticMoveScheduleEntryTarget::DaySection {
            day_number,
            section_name,
        },
        (None, None, _) => {
            return Err(ToolError::InvalidParams(
                "Specify either section_id or day_number".into(),
            ));
        }
    };

    let result = ctx
        .vault
        .move_schedule_entry_semantic(MoveScheduleEntrySemanticInput {
            entry_id: args.entry_id,
            expected_trip_id: args.trip_id.clone(),
            target,
            target_index: args.target_index,
        })?;

    let trip_hint = args
        .trip_id
        .as_deref()
        .or_else(|| {
            result
                .entry
                .entry
                .linked_card
                .as_ref()
                .map(|c| c.trip_id.as_str())
        });
    let currency = resolve_trip_currency_for_day(ctx.vault, trip_hint, &result.entry.day_id);

    ToolCallResult::json(&json!({
        "entry": SemanticScheduleEntryResult::from_resolved(result.entry, &currency),
        "sectionCreated": result.section_created
    }))
}

fn handle_delete_schedule_entry(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: DeleteScheduleEntryArgs = parse_tool_args(arguments)?;
    ctx.vault.delete_schedule_entry(&args.entry_id)?;
    ToolCallResult::json(&json!({
        "deletedEntryId": args.entry_id
    }))
}

fn parse_day_target(
    day_id: Option<String>,
    trip_id: Option<String>,
    day_number: Option<usize>,
) -> Result<ScheduleDayTarget, ToolError> {
    match (day_id, trip_id, day_number) {
        (Some(_), Some(_), _) | (Some(_), _, Some(_)) => Err(ToolError::InvalidParams(
            "Specify either day_id or trip_id + day_number, not both".into(),
        )),
        (Some(day_id), None, None) => Ok(ScheduleDayTarget::DayId(day_id)),
        (None, Some(trip_id), Some(day_number)) => Ok(ScheduleDayTarget::TripDay {
            trip_id,
            day_number,
        }),
        (None, _, _) => Err(ToolError::InvalidParams(
            "Specify either day_id or both trip_id and day_number".into(),
        )),
    }
}

fn handle_create_section(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: CreateSectionArgs = parse_tool_args(arguments)?;
    let target = parse_day_target(args.day_id, args.trip_id, args.day_number)?;
    let created = ctx.vault.create_section_for_day(target, &args.name)?;
    ToolCallResult::json(&json!({
        "section": SemanticSectionResult::from_section(created.section, Some(created.day_number))
    }))
}

fn handle_rename_section(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: RenameSectionArgs = parse_tool_args(arguments)?;
    let renamed = ctx.vault.rename_section(&args.section_id, &args.name)?;
    ToolCallResult::json(&json!({
        "section": SemanticSectionResult::from_section(renamed, None)
    }))
}

fn handle_reorder_sections(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: ReorderSectionsArgs = parse_tool_args(arguments)?;
    let target = parse_day_target(args.day_id, args.trip_id, args.day_number)?;
    let (day_id, day_number, sections) = ctx
        .vault
        .reorder_sections_for_day(target, &args.section_ids)?;
    let semantic_sections: Vec<SemanticSectionResult> = sections
        .into_iter()
        .map(|section| SemanticSectionResult::from_section(section, Some(day_number)))
        .collect();
    ToolCallResult::json(&json!({
        "dayId": day_id,
        "dayNumber": day_number,
        "sections": semantic_sections
    }))
}

fn handle_delete_section(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: DeleteSectionArgs = parse_tool_args(arguments)?;
    let summary = ctx.vault.delete_section_with_summary(&args.section_id)?;
    ToolCallResult::json(&json!({
        "deletedSectionId": summary.deleted_section_id,
        "dayId": summary.day_id,
        "allDaySectionId": summary.all_day_section_id,
        "rescuedEntryCount": summary.rescued_entry_count
    }))
}

fn handle_reorder_days(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: ReorderDaysArgs = parse_tool_args(arguments)?;
    ctx.vault.reorder_days(&args.trip_id, &args.day_ids)?;
    let snapshot = ctx.vault.load_full_trip_snapshot(&args.trip_id)?;
    let parsed_start = snapshot
        .trip
        .start_date
        .as_deref()
        .and_then(|raw| NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").ok());

    let days: Vec<SemanticDaySummary> = snapshot
        .schedule_days
        .iter()
        .enumerate()
        .map(|(idx, day)| SemanticDaySummary {
            day_number: idx + 1,
            date: parsed_start.map(|start| {
                (start + Duration::days(idx as i64))
                    .format("%Y-%m-%d")
                    .to_string()
            }),
            day_id: day.id.clone(),
        })
        .collect();

    ToolCallResult::json(&json!({
        "tripId": args.trip_id,
        "days": days
    }))
}

fn handle_export_itinerary_html(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: ExportItineraryHtmlArgs = parse_tool_args(arguments)?;
    let include_backup_ideas = args.include_backup_ideas.unwrap_or(false);
    let include_budget = args.include_budget.unwrap_or(false);
    let (written_path, bytes_written) = ctx.vault.export_itinerary_html_to_file(
        &args.trip_id,
        args.output_path.as_deref(),
        include_backup_ideas,
        include_budget,
    )?;

    ToolCallResult::json(&json!({
        "path": written_path.to_string_lossy(),
        "bytesWritten": bytes_written,
        "tripId": args.trip_id,
        "includeBackupIdeas": include_backup_ideas,
        "includeBudget": include_budget
    }))
}
