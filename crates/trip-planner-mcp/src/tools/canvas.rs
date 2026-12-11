use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Number, Value};
use trip_planner_core::vault::{
    validate_image_fit, validate_location, validate_pastel_group_color, BatchCardInput, Card,
    CreateCardsBatchInput, CreateGroupNodeInput, CreateGroupTreeInput, CreatedGroupTree,
    DeleteCardMode, Group, Location, UpdateCardFieldsInput, UpdateGroupFieldsInput,
    VALID_GROUP_COLORS,
};

use crate::protocol::{
    deserialize_optional_nullable, parse_tool_args, ToolAnnotations, ToolCallResult,
    ToolDefinition, ToolError,
};

use super::budget::{
    parse_create_price_bounds, parse_patch_price_bounds, resolve_trip_currency, SemanticPrice,
};
use super::images::{
    resolve_optional_image_source_with_policy, validate_optional_image_source_spec,
    RemoteImagePolicy,
};
use super::locations::location_input_schema;
use super::{ToolContext, ToolRegistry};

pub const MAX_BATCH_CARDS: usize = 50;
pub const MAX_BATCH_GROUPS: usize = 50;
pub const MAX_BATCH_IMAGE_BYTES: usize = 50 * 1024 * 1024;

/// Shared Card creation specification used by both `create_cards` and `create_group`.
///
/// Kept centralized so image attachment (`image_path` / `image_url`) extends both tools in one place.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardSpecInput {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default, alias = "categoryId")]
    pub category_id: Option<String>,
    #[serde(default, alias = "priceMin")]
    pub price_min: Option<Number>,
    #[serde(default, alias = "priceMax")]
    pub price_max: Option<Number>,
    #[serde(default)]
    pub location: Option<Location>,
    #[serde(default)]
    pub image_fit: Option<String>,
    #[serde(default)]
    pub image_path: Option<String>,
    #[serde(default)]
    pub image_url: Option<String>,
}

impl CardSpecInput {
    fn validate_scalars(&self, policy: &RemoteImagePolicy) -> Result<(), ToolError> {
        parse_create_price_bounds(self.price_min.as_ref(), self.price_max.as_ref())?;
        if let Some(ref loc) = self.location {
            validate_location(loc.clone())?;
        }
        if let Some(ref fit) = self.image_fit {
            validate_image_fit(Some(fit))?;
        }
        validate_optional_image_source_spec(
            self.image_path.as_deref(),
            self.image_url.as_deref(),
            policy,
        )
    }

    pub fn into_batch_card_input(
        self,
        policy: &RemoteImagePolicy,
        total_image_bytes: &mut usize,
    ) -> Result<BatchCardInput, ToolError> {
        self.validate_scalars(policy)?;
        let (price_min_minor, price_max_minor) =
            parse_create_price_bounds(self.price_min.as_ref(), self.price_max.as_ref())?;
        let image =
            resolve_optional_image_source_with_policy(self.image_path, self.image_url, policy)?;
        if let Some(ref preloaded) = image {
            *total_image_bytes = total_image_bytes.saturating_add(preloaded.bytes.len());
            if *total_image_bytes > MAX_BATCH_IMAGE_BYTES {
                return Err(ToolError::InvalidParams(format!(
                    "Total image payload across batch exceeds maximum allowed size of {} bytes",
                    MAX_BATCH_IMAGE_BYTES
                )));
            }
        }
        Ok(BatchCardInput {
            title: self.title,
            notes: self.notes,
            source_url: self.source_url,
            category_id: self.category_id,
            price_min_minor,
            price_max_minor,
            location: self.location,
            image_fit: self.image_fit,
            image,
        })
    }
}

/// JSON schema for a single Card creation spec (shared by `create_cards` and `create_group`).
pub fn card_spec_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "title": {
                "type": ["string", "null"],
                "description": "Optional Card title."
            },
            "notes": {
                "type": ["string", "null"],
                "description": "Optional multi-line Card notes."
            },
            "source_url": {
                "type": ["string", "null"],
                "description": "Optional source link URL."
            },
            "category_id": {
                "type": ["string", "null"],
                "description": "Optional Category ID belonging to the same Trip."
            },
            "price_min": {
                "type": ["number", "null"],
                "minimum": 0,
                "description": "Optional minimum Price in major currency units (up to 2 decimal places). Supplying price_min alone sets an exact Price (min == max); 0 sets Free."
            },
            "price_max": {
                "type": ["number", "null"],
                "minimum": 0,
                "description": "Optional maximum Price in major currency units (requires price_min and must be >= price_min)."
            },
            "location": location_input_schema(true),
            "image_fit": {
                "type": "string",
                "enum": ["fill", "fit"],
                "description": "Image display mode: 'fill' (crop to fill, default) or 'fit' (letterbox)."
            },
            "image_path": {
                "type": ["string", "null"],
                "description": "Optional local filesystem path to an image file to attach. Mutually exclusive with image_url."
            },
            "image_url": {
                "type": ["string", "null"],
                "description": "Optional direct http:// or https:// image URL to download and validate. Mutually exclusive with image_path."
            }
        },
        "additionalProperties": false
    })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SubgroupSpecInput {
    title: String,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    cards: Vec<CardSpecInput>,
    #[serde(default)]
    subgroups: Vec<SubgroupSpecInput>,
}

impl SubgroupSpecInput {
    fn validate_scalars(
        &self,
        policy: &RemoteImagePolicy,
        group_count: &mut usize,
        card_count: &mut usize,
    ) -> Result<(), ToolError> {
        if self.title.trim().is_empty() {
            return Err(ToolError::InvalidParams(
                "Group title cannot be empty".into(),
            ));
        }
        validate_pastel_group_color(self.color.as_deref())?;
        *group_count += 1;
        if *group_count > MAX_BATCH_GROUPS {
            return Err(ToolError::InvalidParams(format!(
                "Too many Groups in one create_group call (maximum {MAX_BATCH_GROUPS})"
            )));
        }
        for card in &self.cards {
            *card_count += 1;
            if *card_count > MAX_BATCH_CARDS {
                return Err(ToolError::InvalidParams(format!(
                    "Too many Cards in one batch (maximum {MAX_BATCH_CARDS})"
                )));
            }
            card.validate_scalars(policy)?;
        }
        for sub in &self.subgroups {
            sub.validate_scalars(policy, group_count, card_count)?;
        }
        Ok(())
    }

    fn into_group_node_input(
        self,
        policy: &RemoteImagePolicy,
        total_image_bytes: &mut usize,
    ) -> Result<CreateGroupNodeInput, ToolError> {
        let cards = self
            .cards
            .into_iter()
            .map(|c| c.into_batch_card_input(policy, total_image_bytes))
            .collect::<Result<Vec<_>, _>>()?;
        let subgroups = self
            .subgroups
            .into_iter()
            .map(|s| s.into_group_node_input(policy, total_image_bytes))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(CreateGroupNodeInput {
            title: self.title,
            color: self.color,
            cards,
            subgroups,
        })
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateGroupArgs {
    trip_id: String,
    title: String,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    parent_group_id: Option<String>,
    #[serde(default)]
    cards: Vec<CardSpecInput>,
    #[serde(default)]
    subgroups: Vec<SubgroupSpecInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateGroupArgs {
    group_id: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    color: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveGroupArgs {
    group_id: String,
    #[serde(default)]
    target_parent_group_id: Option<String>,
    #[serde(default)]
    target_index: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteGroupArgs {
    group_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateCardsArgs {
    trip_id: String,
    #[serde(default)]
    group_id: Option<String>,
    cards: Vec<CardSpecInput>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateCardArgs {
    card_id: String,
    #[serde(default, deserialize_with = "deserialize_optional_nullable")]
    title: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_nullable")]
    notes: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_nullable")]
    source_url: Option<Option<String>>,
    #[serde(
        default,
        alias = "categoryId",
        deserialize_with = "deserialize_optional_nullable"
    )]
    category_id: Option<Option<String>>,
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
    #[serde(default, deserialize_with = "deserialize_optional_nullable")]
    location: Option<Option<Location>>,
    #[serde(default)]
    image_fit: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveCardArgs {
    card_id: String,
    #[serde(default)]
    target_group_id: Option<String>,
    #[serde(default)]
    target_index: Option<usize>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteCardArgs {
    card_id: String,
    #[serde(default)]
    mode: Option<DeleteCardMode>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CanvasCardView {
    id: String,
    group_id: Option<String>,
    category_id: Option<String>,
    sort_order: i64,
    title: Option<String>,
    notes: Option<String>,
    source_url: Option<String>,
    price: Option<SemanticPrice>,
    location: Option<Location>,
    has_image: bool,
    image_path: Option<String>,
    image_fit: String,
}

impl CanvasCardView {
    pub(super) fn from_card(vault_root: &Path, card: &Card, currency: &str) -> Self {
        let image_path = card
            .image_path
            .as_deref()
            .map(|rel| vault_root.join(rel).to_string_lossy().into_owned());
        let price = SemanticPrice::from_optional_bounds(
            card.price_min_minor,
            card.price_max_minor,
            currency,
        );
        Self {
            id: card.id.clone(),
            group_id: card.group_id.clone(),
            category_id: card.category_id.clone(),
            sort_order: card.sort_order,
            title: card.title.clone(),
            notes: card.notes.clone(),
            source_url: card.source_url.clone(),
            price,
            location: card.location.clone(),
            has_image: image_path.is_some(),
            image_path,
            image_fit: card.image_fit.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CanvasGroupView {
    id: String,
    parent_group_id: Option<String>,
    sort_order: i64,
    title: String,
    color: String,
}

impl From<Group> for CanvasGroupView {
    fn from(group: Group) -> Self {
        Self {
            id: group.id,
            parent_group_id: group.parent_group_id,
            sort_order: group.sort_order,
            title: group.title,
            color: group.color,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CreatedGroupTreeView {
    id: String,
    parent_group_id: Option<String>,
    sort_order: i64,
    title: String,
    color: String,
    cards: Vec<CanvasCardView>,
    subgroups: Vec<CreatedGroupTreeView>,
}

impl CreatedGroupTreeView {
    fn from_tree(vault_root: &Path, tree: &CreatedGroupTree, currency: &str) -> Self {
        Self {
            id: tree.group.id.clone(),
            parent_group_id: tree.group.parent_group_id.clone(),
            sort_order: tree.group.sort_order,
            title: tree.group.title.clone(),
            color: tree.group.color.clone(),
            cards: tree
                .cards
                .iter()
                .map(|c| CanvasCardView::from_card(vault_root, c, currency))
                .collect(),
            subgroups: tree
                .subgroups
                .iter()
                .map(|sub| Self::from_tree(vault_root, sub, currency))
                .collect(),
        }
    }
}

fn collect_created_tree_ids(
    tree: &CreatedGroupTree,
    group_ids: &mut Vec<String>,
    card_ids: &mut Vec<String>,
) {
    group_ids.push(tree.group.id.clone());
    for card in &tree.cards {
        card_ids.push(card.id.clone());
    }
    for sub in &tree.subgroups {
        collect_created_tree_ids(sub, group_ids, card_ids);
    }
}

fn subgroup_spec_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "title": {
                "type": "string",
                "description": "Title of the nested sub-Group."
            },
            "color": {
                "type": "string",
                "enum": VALID_GROUP_COLORS,
                "description": "Optional pastel color key (defaults to 'sky')."
            },
            "cards": {
                "type": "array",
                "items": card_spec_schema(),
                "description": "Optional initial Cards created inside this sub-Group."
            },
            "subgroups": {
                "type": "array",
                "items": { "type": "object" },
                "description": "Optional recursive nested sub-Groups (same structure)."
            }
        },
        "required": ["title"],
        "additionalProperties": false
    })
}

/// Coordinate-free Canvas Group and Card tools.
pub fn register(registry: &mut ToolRegistry) {
    registry.register(
        ToolDefinition {
            name: "create_group",
            description: "Create a Canvas Group (top-level auto-placed in open space, or nested inside parent_group_id) with pastel color and optional atomic initial cards and recursive subgroups.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "trip_id": {
                        "type": "string",
                        "description": "ID of the Trip."
                    },
                    "title": {
                        "type": "string",
                        "description": "Title of the new Group."
                    },
                    "color": {
                        "type": "string",
                        "enum": VALID_GROUP_COLORS,
                        "description": "Pastel color key (defaults to 'sky')."
                    },
                    "parent_group_id": {
                        "type": ["string", "null"],
                        "description": "Optional parent Group ID for nesting; omit or pass null for a top-level Group."
                    },
                    "cards": {
                        "type": "array",
                        "items": card_spec_schema(),
                        "description": "Optional initial Cards created atomically inside this Group."
                    },
                    "subgroups": {
                        "type": "array",
                        "items": subgroup_spec_schema(),
                        "description": "Optional nested sub-Groups created atomically inside this Group."
                    }
                },
                "required": ["trip_id", "title"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Create Group", false),
        },
        handle_create_group,
    );

    registry.register(
        ToolDefinition {
            name: "update_group",
            description: "Update a Group's title and/or pastel color. Omit fields to keep their current values.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "group_id": {
                        "type": "string",
                        "description": "ID of the Group to update."
                    },
                    "title": {
                        "type": "string",
                        "description": "Updated non-empty Group title."
                    },
                    "color": {
                        "type": "string",
                        "enum": VALID_GROUP_COLORS,
                        "description": "Updated pastel color key."
                    }
                },
                "required": ["group_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Update Group", true),
        },
        handle_update_group,
    );

    registry.register(
        ToolDefinition {
            name: "move_group",
            description: "Move or reorder a Group into another Group (target_parent_group_id + optional target_index), or extract a nested Group to the Canvas root (target_parent_group_id: null) with automatic non-overlapping placement.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "group_id": {
                        "type": "string",
                        "description": "ID of the Group to move."
                    },
                    "target_parent_group_id": {
                        "type": ["string", "null"],
                        "description": "Destination parent Group ID, or null/omitted to move to the Canvas root."
                    },
                    "target_index": {
                        "type": "integer",
                        "minimum": 0,
                        "description": "Optional 0-based sibling index inside target_parent_group_id."
                    }
                },
                "required": ["group_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Move Group", true),
        },
        handle_move_group,
    );

    registry.register(
        ToolDefinition {
            name: "delete_group",
            description: "Non-destructively delete a Group while preserving all its child Cards and sub-Groups (promoting nested children to the parent Group, or top-level children to the Canvas root using overlap-safe auto-placement).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "group_id": {
                        "type": "string",
                        "description": "ID of the Group to delete."
                    }
                },
                "required": ["group_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::confirmation_required("Delete Group"),
        },
        handle_delete_group,
    );

    registry.register(
        ToolDefinition {
            name: "create_cards",
            description: "Atomically create one or more Cards inside an existing Group (group_id) or auto-placed in a non-overlapping grid at the Canvas root.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "trip_id": {
                        "type": "string",
                        "description": "ID of the Trip."
                    },
                    "group_id": {
                        "type": ["string", "null"],
                        "description": "Optional target Group ID. Omit or pass null to auto-place as ungrouped root Cards."
                    },
                    "cards": {
                        "type": "array",
                        "minItems": 1,
                        "items": card_spec_schema(),
                        "description": "Non-empty list of Cards to create atomically."
                    }
                },
                "required": ["trip_id", "cards"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Create Cards", false),
        },
        handle_create_cards,
    );

    registry.register(
        ToolDefinition {
            name: "update_card",
            description: "Update a Card's title, notes, source_url, category_id, price_min/price_max (major currency units), location ({ name, address?, latitude, longitude }), and/or image_fit ('fill' or 'fit'). Omit fields to keep current values; pass null to clear title, notes, source_url, category_id, location, or price_min (clears Price). Passing price_min alone sets an exact Price (min == max).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "card_id": {
                        "type": "string",
                        "description": "ID of the Card to update."
                    },
                    "title": {
                        "type": ["string", "null"],
                        "description": "Updated Card title, or null to clear."
                    },
                    "notes": {
                        "type": ["string", "null"],
                        "description": "Updated Card notes, or null to clear."
                    },
                    "source_url": {
                        "type": ["string", "null"],
                        "description": "Updated source URL, or null to clear."
                    },
                    "category_id": {
                        "type": ["string", "null"],
                        "description": "Updated Category ID belonging to the same Trip, or null to clear. Omit to keep current Category."
                    },
                    "price_min": {
                        "type": ["number", "null"],
                        "minimum": 0,
                        "description": "Updated minimum Price in major currency units (up to 2 decimals), or null to clear Price. Supplying price_min alone sets exact Price (min == max)."
                    },
                    "price_max": {
                        "type": ["number", "null"],
                        "minimum": 0,
                        "description": "Updated maximum Price in major currency units (requires price_min and must be >= price_min)."
                    },
                    "location": location_input_schema(true),
                    "image_fit": {
                        "type": "string",
                        "enum": ["fill", "fit"],
                        "description": "Updated image display mode ('fill' or 'fit')."
                    }
                },
                "required": ["card_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Update Card", true),
        },
        handle_update_card,
    );

    registry.register(
        ToolDefinition {
            name: "move_card",
            description: "Move or reorder a Card into a target Group (target_group_id + optional target_index), or extract a grouped Card to the Canvas root (target_group_id: null) with automatic non-overlapping placement.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "card_id": {
                        "type": "string",
                        "description": "ID of the Card to move."
                    },
                    "target_group_id": {
                        "type": ["string", "null"],
                        "description": "Destination Group ID, or null/omitted to move to the Canvas root."
                    },
                    "target_index": {
                        "type": "integer",
                        "minimum": 0,
                        "description": "Optional 0-based sibling index inside target_group_id."
                    }
                },
                "required": ["card_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Move Card", true),
        },
        handle_move_card,
    );

    registry.register(
        ToolDefinition {
            name: "delete_card",
            description: "Delete a Card from the Canvas. When the Card is linked to Schedule Entries, provide mode: 'delete_entries' or 'detach_entries'.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "card_id": {
                        "type": "string",
                        "description": "ID of the Card to delete."
                    },
                    "mode": {
                        "type": "string",
                        "enum": ["delete_entries", "detach_entries"],
                        "description": "Required when the Card is linked to Schedule Entries."
                    }
                },
                "required": ["card_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::confirmation_required("Delete Card"),
        },
        handle_delete_card,
    );
}

fn handle_create_group(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: CreateGroupArgs = parse_tool_args(arguments)?;

    // Validate all scalar inputs, batch bounds, and target Trip/parent Group BEFORE image I/O.
    if args.title.trim().is_empty() {
        return Err(ToolError::InvalidParams(
            "Group title cannot be empty".into(),
        ));
    }
    validate_pastel_group_color(args.color.as_deref())?;
    let mut group_count = 1usize;
    let mut card_count = 0usize;
    for card in &args.cards {
        card_count += 1;
        if card_count > MAX_BATCH_CARDS {
            return Err(ToolError::InvalidParams(format!(
                "Too many Cards in one batch (maximum {MAX_BATCH_CARDS})"
            )));
        }
        card.validate_scalars(&ctx.remote_image_policy)?;
    }
    for sub in &args.subgroups {
        sub.validate_scalars(&ctx.remote_image_policy, &mut group_count, &mut card_count)?;
    }
    ctx.vault.ensure_trip_and_optional_group(
        &args.trip_id,
        args.parent_group_id.as_deref(),
        "Parent group",
    )?;
    if group_has_images(&args.cards, &args.subgroups) {
        let mut category_ids = Vec::new();
        collect_group_category_ids(&args.cards, &args.subgroups, &mut category_ids);
        prevalidate_category_ids_for_image_batch(ctx, &args.trip_id, &category_ids)?;
    }

    let mut total_image_bytes = 0usize;
    let cards = args
        .cards
        .into_iter()
        .map(|c| c.into_batch_card_input(&ctx.remote_image_policy, &mut total_image_bytes))
        .collect::<Result<Vec<_>, _>>()?;
    let subgroups = args
        .subgroups
        .into_iter()
        .map(|s| s.into_group_node_input(&ctx.remote_image_policy, &mut total_image_bytes))
        .collect::<Result<Vec<_>, _>>()?;

    let currency = resolve_trip_currency(ctx.vault, &args.trip_id);
    let tree = ctx.vault.create_group_tree_auto_placed(CreateGroupTreeInput {
        trip_id: args.trip_id,
        parent_group_id: args.parent_group_id,
        root: CreateGroupNodeInput {
            title: args.title,
            color: args.color,
            cards,
            subgroups,
        },
    })?;

    let mut created_group_ids = Vec::new();
    let mut created_card_ids = Vec::new();
    collect_created_tree_ids(&tree, &mut created_group_ids, &mut created_card_ids);
    let view = CreatedGroupTreeView::from_tree(ctx.vault.vault_root(), &tree, &currency);

    ToolCallResult::json(&json!({
        "group": view,
        "createdGroupIds": created_group_ids,
        "createdCardIds": created_card_ids
    }))
}

fn handle_update_group(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: UpdateGroupArgs = parse_tool_args(arguments)?;
    let updated = ctx.vault.update_group_fields(UpdateGroupFieldsInput {
        id: args.group_id,
        title: args.title,
        color: args.color,
    })?;
    ToolCallResult::json(&json!({ "group": CanvasGroupView::from(updated) }))
}

fn handle_move_group(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: MoveGroupArgs = parse_tool_args(arguments)?;
    let moved = ctx.vault.move_group_auto_placed(
        &args.group_id,
        args.target_parent_group_id.as_deref(),
        args.target_index,
    )?;
    ToolCallResult::json(&json!({ "group": CanvasGroupView::from(moved) }))
}

fn handle_delete_group(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: DeleteGroupArgs = parse_tool_args(arguments)?;
    let summary = ctx.vault.delete_group_with_summary(&args.group_id)?;
    ToolCallResult::json(&json!({
        "deletedGroupId": summary.deleted_group_id,
        "promotedToParentGroupId": summary.promoted_to_parent_group_id,
        "promotedCardIds": summary.promoted_card_ids,
        "promotedGroupIds": summary.promoted_group_ids
    }))
}

fn handle_create_cards(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: CreateCardsArgs = parse_tool_args(arguments)?;

    // Validate batch bounds, card scalars, and target Trip/Group BEFORE image I/O.
    if args.cards.is_empty() {
        return Err(ToolError::InvalidParams(
            "cards must contain at least one Card".into(),
        ));
    }
    if args.cards.len() > MAX_BATCH_CARDS {
        return Err(ToolError::InvalidParams(format!(
            "Too many Cards in one batch (maximum {MAX_BATCH_CARDS})"
        )));
    }
    for card in &args.cards {
        card.validate_scalars(&ctx.remote_image_policy)?;
    }
    ctx.vault.ensure_trip_and_optional_group(
        &args.trip_id,
        args.group_id.as_deref(),
        "Group",
    )?;
    if args
        .cards
        .iter()
        .any(|c| c.image_path.is_some() || c.image_url.is_some())
    {
        let category_ids: Vec<&str> = args
            .cards
            .iter()
            .filter_map(|c| c.category_id.as_deref())
            .collect();
        prevalidate_category_ids_for_image_batch(ctx, &args.trip_id, &category_ids)?;
    }

    let mut total_image_bytes = 0usize;
    let cards = args
        .cards
        .into_iter()
        .map(|c| c.into_batch_card_input(&ctx.remote_image_policy, &mut total_image_bytes))
        .collect::<Result<Vec<_>, _>>()?;

    let currency = resolve_trip_currency(ctx.vault, &args.trip_id);
    let created = ctx.vault.create_cards_auto_placed(CreateCardsBatchInput {
        trip_id: args.trip_id,
        group_id: args.group_id,
        cards,
    })?;

    let created_card_ids: Vec<String> = created.iter().map(|c| c.id.clone()).collect();
    let views: Vec<CanvasCardView> = created
        .iter()
        .map(|c| CanvasCardView::from_card(ctx.vault.vault_root(), c, &currency))
        .collect();

    ToolCallResult::json(&json!({
        "cards": views,
        "createdCardIds": created_card_ids
    }))
}

fn handle_update_card(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: UpdateCardArgs = parse_tool_args(arguments)?;
    let (price_min_minor, price_max_minor) = parse_patch_price_bounds(
        args.price_min.as_ref().map(|opt| opt.as_ref()),
        args.price_max.as_ref().map(|opt| opt.as_ref()),
    )?;
    let updated = ctx.vault.update_card_fields(UpdateCardFieldsInput {
        id: args.card_id,
        title: args.title,
        notes: args.notes,
        source_url: args.source_url,
        category_id: args.category_id,
        price_min_minor,
        price_max_minor,
        location: args.location,
        image_fit: args.image_fit,
    })?;
    let currency = resolve_trip_currency(ctx.vault, &updated.trip_id);
    let view = CanvasCardView::from_card(ctx.vault.vault_root(), &updated, &currency);
    ToolCallResult::json(&json!({ "card": view }))
}

fn group_has_images(cards: &[CardSpecInput], subgroups: &[SubgroupSpecInput]) -> bool {
    cards
        .iter()
        .any(|c| c.image_path.is_some() || c.image_url.is_some())
        || subgroups
            .iter()
            .any(|s| group_has_images(&s.cards, &s.subgroups))
}

fn collect_group_category_ids<'a>(
    cards: &'a [CardSpecInput],
    subgroups: &'a [SubgroupSpecInput],
    out: &mut Vec<&'a str>,
) {
    for card in cards {
        if let Some(cid) = card.category_id.as_deref() {
            out.push(cid);
        }
    }
    for sub in subgroups {
        collect_group_category_ids(&sub.cards, &sub.subgroups, out);
    }
}

fn prevalidate_category_ids_for_image_batch(
    ctx: &ToolContext<'_>,
    trip_id: &str,
    category_ids: &[&str],
) -> Result<(), ToolError> {
    if category_ids.is_empty() {
        return Ok(());
    }
    let valid_ids: HashSet<String> = ctx
        .vault
        .list_categories(trip_id)?
        .into_iter()
        .map(|cat| cat.id)
        .collect();
    for raw in category_ids {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && !valid_ids.contains(trimmed) {
            return Err(ToolError::InvalidParams(format!(
                "Category '{trimmed}' was not found in Trip {trip_id}"
            )));
        }
    }
    Ok(())
}

fn handle_move_card(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: MoveCardArgs = parse_tool_args(arguments)?;
    let moved = ctx.vault.move_card_auto_placed(
        &args.card_id,
        args.target_group_id.as_deref(),
        args.target_index,
    )?;
    let currency = resolve_trip_currency(ctx.vault, &moved.trip_id);
    let view = CanvasCardView::from_card(ctx.vault.vault_root(), &moved, &currency);
    ToolCallResult::json(&json!({ "card": view }))
}

fn handle_delete_card(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: DeleteCardArgs = parse_tool_args(arguments)?;
    ctx.vault.delete_card(&args.card_id, args.mode)?;
    ToolCallResult::json(&json!({
        "deletedCardId": args.card_id,
        "mode": args.mode
    }))
}
