pub mod budget;
pub mod canvas;
pub mod categories;
pub mod images;
pub mod locations;
pub mod schedule;
pub mod trips;

use serde_json::Value;
use trip_planner_core::vault::VaultService;

use crate::protocol::{ToolCallResult, ToolDefinition, ToolError};
use crate::tools::images::RemoteImagePolicy;

pub struct ToolContext<'a> {
    pub vault: &'a VaultService,
    pub remote_image_policy: RemoteImagePolicy,
}

pub type ToolHandler = fn(&ToolContext<'_>, Value) -> Result<ToolCallResult, ToolError>;

pub struct RegisteredTool {
    pub definition: ToolDefinition,
    pub handler: ToolHandler,
}

pub struct ToolRegistry {
    tools: Vec<RegisteredTool>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self { tools: Vec::new() }
    }

    pub fn with_default_tools() -> Self {
        let mut registry = Self::new();
        trips::register(&mut registry);
        categories::register(&mut registry);
        canvas::register(&mut registry);
        schedule::register(&mut registry);
        images::register(&mut registry);
        locations::register(&mut registry);
        registry
    }

    pub fn register(&mut self, definition: ToolDefinition, handler: ToolHandler) {
        self.tools.push(RegisteredTool {
            definition,
            handler,
        });
    }

    pub fn definitions(&self) -> Vec<&ToolDefinition> {
        self.tools.iter().map(|tool| &tool.definition).collect()
    }

    pub fn call(
        &self,
        ctx: &ToolContext<'_>,
        name: &str,
        arguments: Value,
    ) -> Option<Result<ToolCallResult, ToolError>> {
        self.tools
            .iter()
            .find(|tool| tool.definition.name == name)
            .map(|tool| (tool.handler)(ctx, arguments))
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::with_default_tools()
    }
}
