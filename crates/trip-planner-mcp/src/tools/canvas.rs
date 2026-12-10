use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use trip_planner_core::vault::{
    validate_image_fit, BatchCardInput, Card, CreateCardsBatchInput, CreateGroupNodeInput,
    CreateGroupTreeInput, CreatedGroupTree, DeleteCardMode, Group, UpdateCardFieldsInput,
    UpdateGroupFieldsInput, VaultService, VALID_GROUP_COLORS,
};

use crate::protocol::{parse_tool_args, ToolCallResult, ToolDefinition, ToolError};

use super::images::resolve_optional_image_source;
use super::ToolRegistry;

fn deserialize_optional_nullable<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Some(Option::<String>::deserialize(deserializer)?))
}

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
    #[serde(default)]
    pub image_fit: Option<String>,
    #[serde(default)]
    pub image_path: Option<String>,
    #[serde(default)]
    pub image_url: Option<String>,
}

impl CardSpecInput {
    pub fn into_batch_card_input(self) -> Result<BatchCardInput, ToolError> {
        if let Some(ref fit) = self.image_fit {
            validate_image_fit(Some(fit))?;
        }
        let image = resolve_optional_image_source(self.image_path, self.image_url)?;
        Ok(BatchCardInput {
            title: self.title,
            notes: self.notes,
            source_url: self.source_url,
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
    fn into_group_node_input(self) -> Result<CreateGroupNodeInput, ToolError> {
        let cards = self
            .cards
            .into_iter()
            .map(CardSpecInput::into_batch_card_input)
            .collect::<Result<Vec<_>, _>>()?;
        let subgroups = self
            .subgroups
            .into_iter()
            .map(SubgroupSpecInput::into_group_node_input)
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
    sort_order: i64,
    title: Option<String>,
    notes: Option<String>,
    source_url: Option<String>,
    has_image: bool,
    image_path: Option<String>,
    image_fit: String,
}

impl CanvasCardView {
    pub(super) fn from_card(vault_root: &Path, card: &Card) -> Self {
        let image_path = card
            .image_path
            .as_deref()
            .map(|rel| vault_root.join(rel).to_string_lossy().into_owned());
        Self {
            id: card.id.clone(),
            group_id: card.group_id.clone(),
            sort_order: card.sort_order,
            title: card.title.clone(),
            notes: card.notes.clone(),
            source_url: card.source_url.clone(),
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
    fn from_tree(vault_root: &Path, tree: &CreatedGroupTree) -> Self {
        Self {
            id: tree.group.id.clone(),
            parent_group_id: tree.group.parent_group_id.clone(),
            sort_order: tree.group.sort_order,
            title: tree.group.title.clone(),
            color: tree.group.color.clone(),
            cards: tree
                .cards
                .iter()
                .map(|c| CanvasCardView::from_card(vault_root, c))
                .collect(),
            subgroups: tree
                .subgroups
                .iter()
                .map(|sub| Self::from_tree(vault_root, sub))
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
        },
        handle_delete_group,
    );

    registry.register(
        ToolDefinition {
            name: "create_cards",
            description: "Atomically create one or more Cards inside an existing Group (group_id) or auto-placed as a non-overlapping cluster at the Canvas root.",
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
        },
        handle_create_cards,
    );

    registry.register(
        ToolDefinition {
            name: "update_card",
            description: "Update a Card's title, notes, source_url, and/or image_fit ('fill' or 'fit'). Omit fields to keep current values; pass null to clear title, notes, or source_url.",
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
                    "image_fit": {
                        "type": "string",
                        "enum": ["fill", "fit"],
                        "description": "Updated image display mode ('fill' or 'fit')."
                    }
                },
                "required": ["card_id"],
                "additionalProperties": false
            }),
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
        },
        handle_delete_card,
    );
}

fn handle_create_group(vault: &VaultService, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: CreateGroupArgs = parse_tool_args(arguments)?;
    let cards = args
        .cards
        .into_iter()
        .map(CardSpecInput::into_batch_card_input)
        .collect::<Result<Vec<_>, _>>()?;
    let subgroups = args
        .subgroups
        .into_iter()
        .map(SubgroupSpecInput::into_group_node_input)
        .collect::<Result<Vec<_>, _>>()?;

    let tree = vault.create_group_tree_auto_placed(CreateGroupTreeInput {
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
    let view = CreatedGroupTreeView::from_tree(vault.vault_root(), &tree);

    ToolCallResult::json(&json!({
        "group": view,
        "createdGroupIds": created_group_ids,
        "createdCardIds": created_card_ids
    }))
}

fn handle_update_group(vault: &VaultService, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: UpdateGroupArgs = parse_tool_args(arguments)?;
    let updated = vault.update_group_fields(UpdateGroupFieldsInput {
        id: args.group_id,
        title: args.title,
        color: args.color,
    })?;
    ToolCallResult::json(&json!({ "group": CanvasGroupView::from(updated) }))
}

fn handle_move_group(vault: &VaultService, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: MoveGroupArgs = parse_tool_args(arguments)?;
    let moved = vault.move_group_auto_placed(
        &args.group_id,
        args.target_parent_group_id.as_deref(),
        args.target_index,
    )?;
    ToolCallResult::json(&json!({ "group": CanvasGroupView::from(moved) }))
}

fn handle_delete_group(vault: &VaultService, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: DeleteGroupArgs = parse_tool_args(arguments)?;
    let summary = vault.delete_group_with_summary(&args.group_id)?;
    ToolCallResult::json(&json!({
        "deletedGroupId": summary.deleted_group_id,
        "promotedToParentGroupId": summary.promoted_to_parent_group_id,
        "promotedCardIds": summary.promoted_card_ids,
        "promotedGroupIds": summary.promoted_group_ids
    }))
}

fn handle_create_cards(vault: &VaultService, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: CreateCardsArgs = parse_tool_args(arguments)?;
    let cards = args
        .cards
        .into_iter()
        .map(CardSpecInput::into_batch_card_input)
        .collect::<Result<Vec<_>, _>>()?;

    let created = vault.create_cards_auto_placed(CreateCardsBatchInput {
        trip_id: args.trip_id,
        group_id: args.group_id,
        cards,
    })?;

    let created_card_ids: Vec<String> = created.iter().map(|c| c.id.clone()).collect();
    let views: Vec<CanvasCardView> = created
        .iter()
        .map(|c| CanvasCardView::from_card(vault.vault_root(), c))
        .collect();

    ToolCallResult::json(&json!({
        "cards": views,
        "createdCardIds": created_card_ids
    }))
}

fn handle_update_card(vault: &VaultService, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: UpdateCardArgs = parse_tool_args(arguments)?;
    let updated = vault.update_card_fields(UpdateCardFieldsInput {
        id: args.card_id,
        title: args.title,
        notes: args.notes,
        source_url: args.source_url,
        image_fit: args.image_fit,
    })?;
    let view = CanvasCardView::from_card(vault.vault_root(), &updated);
    ToolCallResult::json(&json!({ "card": view }))
}

fn handle_move_card(vault: &VaultService, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: MoveCardArgs = parse_tool_args(arguments)?;
    let moved = vault.move_card_auto_placed(
        &args.card_id,
        args.target_group_id.as_deref(),
        args.target_index,
    )?;
    let view = CanvasCardView::from_card(vault.vault_root(), &moved);
    ToolCallResult::json(&json!({ "card": view }))
}

fn handle_delete_card(vault: &VaultService, arguments: Value) -> Result<ToolCallResult, ToolError> {
    let args: DeleteCardArgs = parse_tool_args(arguments)?;
    vault.delete_card(&args.card_id, args.mode)?;
    ToolCallResult::json(&json!({
        "deletedCardId": args.card_id,
        "mode": args.mode
    }))
}
