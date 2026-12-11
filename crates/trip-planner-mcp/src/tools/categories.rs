use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use trip_planner_core::vault::{
    Category, CreateCategoryInput, UpdateCategoryFieldsInput, VALID_GROUP_COLORS,
};

use crate::protocol::{
    parse_tool_args, ToolAnnotations, ToolCallResult, ToolDefinition, ToolError,
};

use super::{ToolContext, ToolRegistry};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticCategory {
    pub id: String,
    pub name: String,
    pub color: String,
    pub sort_order: i64,
}

impl From<Category> for SemanticCategory {
    fn from(category: Category) -> Self {
        Self {
            id: category.id,
            name: category.name,
            color: category.color,
            sort_order: category.sort_order,
        }
    }
}

impl From<&Category> for SemanticCategory {
    fn from(category: &Category) -> Self {
        Self {
            id: category.id.clone(),
            name: category.name.clone(),
            color: category.color.clone(),
            sort_order: category.sort_order,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListCategoriesArgs {
    trip_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateCategoryArgs {
    trip_id: String,
    name: String,
    #[serde(default)]
    color: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateCategoryArgs {
    category_id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    color: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteCategoryArgs {
    category_id: String,
}

pub fn register(registry: &mut ToolRegistry) {
    registry.register(
        ToolDefinition {
            name: "list_categories",
            description: "List all Categories belonging to a Trip in sort order (id, name, color, sortOrder).",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "trip_id": {
                        "type": "string",
                        "description": "ID of the Trip."
                    }
                },
                "required": ["trip_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::read_only("List Categories"),
        },
        handle_list_categories,
    );

    registry.register(
        ToolDefinition {
            name: "create_category",
            description: "Create a custom Category for a Trip with a unique non-empty name and pastel color (defaults to 'sky').",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "trip_id": {
                        "type": "string",
                        "description": "ID of the Trip."
                    },
                    "name": {
                        "type": "string",
                        "description": "Unique non-empty Category name within the Trip."
                    },
                    "color": {
                        "type": "string",
                        "enum": VALID_GROUP_COLORS,
                        "description": "Optional pastel color key (defaults to 'sky')."
                    }
                },
                "required": ["trip_id", "name"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Create Category", false),
        },
        handle_create_category,
    );

    registry.register(
        ToolDefinition {
            name: "update_category",
            description: "Update a Category's name and/or pastel color. Omit fields to keep their current values.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "category_id": {
                        "type": "string",
                        "description": "ID of the Category to update."
                    },
                    "name": {
                        "type": "string",
                        "description": "Updated unique non-empty Category name."
                    },
                    "color": {
                        "type": "string",
                        "enum": VALID_GROUP_COLORS,
                        "description": "Updated pastel color key."
                    }
                },
                "required": ["category_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::non_destructive_write("Update Category", true),
        },
        handle_update_category,
    );

    registry.register(
        ToolDefinition {
            name: "delete_category",
            description: "Non-destructively delete a Category from a Trip, resetting any Cards and standalone Schedule Entries using it back to uncategorized without deleting them.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "category_id": {
                        "type": "string",
                        "description": "ID of the Category to delete."
                    }
                },
                "required": ["category_id"],
                "additionalProperties": false
            }),
            annotations: ToolAnnotations::confirmation_required("Delete Category"),
        },
        handle_delete_category,
    );
}

fn handle_list_categories(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: ListCategoriesArgs = parse_tool_args(arguments)?;
    let categories: Vec<SemanticCategory> = ctx
        .vault
        .list_categories(&args.trip_id)?
        .into_iter()
        .map(SemanticCategory::from)
        .collect();
    ToolCallResult::json(&json!({ "categories": categories }))
}

fn handle_create_category(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: CreateCategoryArgs = parse_tool_args(arguments)?;
    let created = ctx.vault.create_category(CreateCategoryInput {
        trip_id: args.trip_id,
        name: args.name,
        color: args.color,
    })?;
    ToolCallResult::json(&json!({ "category": SemanticCategory::from(created) }))
}

fn handle_update_category(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: UpdateCategoryArgs = parse_tool_args(arguments)?;
    let updated = ctx.vault.update_category_fields(UpdateCategoryFieldsInput {
        id: args.category_id,
        name: args.name,
        color: args.color,
    })?;
    ToolCallResult::json(&json!({ "category": SemanticCategory::from(updated) }))
}

fn handle_delete_category(
    ctx: &ToolContext<'_>,
    arguments: Value,
) -> Result<ToolCallResult, ToolError> {
    let args: DeleteCategoryArgs = parse_tool_args(arguments)?;
    let summary = ctx.vault.delete_category_with_summary(&args.category_id)?;
    ToolCallResult::json(&json!({
        "deletedCategoryId": summary.deleted_category_id,
        "clearedCardCount": summary.cleared_card_count,
        "clearedEntryCount": summary.cleared_entry_count
    }))
}
