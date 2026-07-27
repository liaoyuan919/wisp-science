//! Tool contract used by Skills and read-only MCP adapters.

use crate::env::{ToolEnv, ToolResult};
use async_trait::async_trait;
use serde_json::Value;
use wisp_llm::ToolSchema;

#[async_trait]
pub trait Tool: Send + Sync {
    fn name(&self) -> &str;
    fn schema(&self) -> ToolSchema;

    fn defer_schema(&self) -> bool {
        false
    }

    async fn run(&self, args: &Value, env: &dyn ToolEnv) -> ToolResult;
}
