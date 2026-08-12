//! Read-only tool contracts and deferred discovery for Wisp Science-THU.

pub mod env;
pub mod tool;

pub use env::{Approval, ImageData, ToolEnv, ToolEvent, ToolResult};
pub use tool::Tool;

use serde_json::Value;
use wisp_llm::ToolSchema;

const SEARCH_MCP_TOOLS: &str = "search_mcp_tools";
const USE_MCP_TOOL: &str = "use_mcp_tool";
const DEFAULT_SEARCH_LIMIT: usize = 5;
const MAX_SEARCH_LIMIT: usize = 10;

pub struct Registry {
    tools: Vec<Box<dyn Tool>>,
}

impl Registry {
    pub fn empty() -> Self {
        Self { tools: Vec::new() }
    }

    pub fn add(&mut self, tool: Box<dyn Tool>) {
        self.tools.push(tool);
    }

    pub fn schemas(&self) -> Vec<ToolSchema> {
        let mut schemas: Vec<_> = self
            .tools
            .iter()
            .filter(|tool| !tool.defer_schema())
            .map(|tool| tool.schema())
            .collect();
        if self.tools.iter().any(|tool| tool.defer_schema()) {
            schemas.push(search_mcp_tools_schema());
            schemas.push(use_mcp_tool_schema());
        }
        schemas
    }

    pub fn names(&self) -> Vec<&str> {
        self.tools.iter().map(|tool| tool.name()).collect()
    }

    pub fn get(&self, name: &str) -> Option<&dyn Tool> {
        self.tools
            .iter()
            .find(|tool| tool.name() == name)
            .map(|tool| tool.as_ref())
    }

    pub async fn run(&self, name: &str, args: &Value, env: &dyn ToolEnv) -> ToolResult {
        if name == SEARCH_MCP_TOOLS {
            return self.search_mcp_tools(args);
        }
        if name == USE_MCP_TOOL {
            let Some(tool_name) = args.get("tool_name").and_then(Value::as_str) else {
                return ToolResult::fail("missing required argument 'tool_name'");
            };
            let Some(tool_input) = args.get("tool_input").filter(|value| value.is_object()) else {
                return ToolResult::fail("'tool_input' must be a JSON object");
            };
            let Some(tool) = self
                .tools
                .iter()
                .find(|tool| tool.defer_schema() && tool.name() == tool_name)
            else {
                return ToolResult::fail(format!(
                    "deferred MCP tool '{tool_name}' not found; call '{SEARCH_MCP_TOOLS}' first"
                ));
            };
            if env.approval_mode(tool.name()).await == Approval::Deny {
                return ToolResult::fail(
                    "database-call budget exhausted; stop retrieval and summarize successful results",
                );
            }
            env.emit(ToolEvent::Invocation {
                category: "mcp",
                name: tool_name.to_string(),
            })
            .await;
            let result = tool.run(tool_input, env).await;
            env.emit(ToolEvent::Result { ok: result.success }).await;
            return result;
        }
        let Some(tool) = self.get(name) else {
            return ToolResult::fail(format!("unknown tool '{name}'"));
        };
        if tool.defer_schema() {
            return ToolResult::fail(format!(
                "deferred MCP tool '{name}' must be called through '{USE_MCP_TOOL}'"
            ));
        }
        run_registered_tool(tool, args, env).await
    }

    fn search_mcp_tools(&self, args: &Value) -> ToolResult {
        let Some(query) = args
            .get("query")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|query| !query.is_empty())
        else {
            return ToolResult::fail("missing required argument 'query'");
        };
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .map(|value| value as usize)
            .unwrap_or(DEFAULT_SEARCH_LIMIT)
            .clamp(1, MAX_SEARCH_LIMIT);
        let query = query.to_lowercase();
        let browse = query == "*";
        let terms: Vec<_> = query.split_whitespace().collect();
        let total_hidden_tools = self.tools.iter().filter(|tool| tool.defer_schema()).count();
        let mut matches = Vec::new();
        for tool in self.tools.iter().filter(|tool| tool.defer_schema()) {
            let schema = tool.schema();
            let name = schema.function.name.to_lowercase();
            let description = schema.function.description.to_lowercase();
            let parameters = schema.function.parameters.to_string().to_lowercase();
            let mut score = usize::from(browse);
            if name == query {
                score += 1_000;
            } else if name.contains(&query) {
                score += 100;
            }
            if description.contains(&query) {
                score += 50;
            }
            for term in &terms {
                score += usize::from(name.contains(term)) * 20;
                score += usize::from(description.contains(term)) * 5;
                score += usize::from(parameters.contains(term));
            }
            if score > 0 {
                matches.push((score, schema));
            }
        }
        matches.sort_by(|(left_score, left), (right_score, right)| {
            right_score
                .cmp(left_score)
                .then_with(|| left.function.name.cmp(&right.function.name))
        });
        let matched_tools = matches.len();
        let results: Vec<_> = matches
            .into_iter()
            .take(limit)
            .map(|(_, schema)| {
                serde_json::json!({
                    "tool_name": schema.function.name,
                    "description": truncate_chars(&schema.function.description, 2_048),
                    "input_schema": schema.function.parameters,
                })
            })
            .collect();
        ToolResult::ok(
            serde_json::to_string_pretty(&serde_json::json!({
                "results": results,
                "matched_tools": matched_tools,
                "total_hidden_tools": total_hidden_tools,
                "next": "Call 'use_mcp_tool' with a returned tool_name and matching tool_input.",
            }))
            .unwrap_or_default(),
        )
    }
}

async fn run_registered_tool(tool: &dyn Tool, args: &Value, env: &dyn ToolEnv) -> ToolResult {
    if env.approval_mode(tool.name()).await == Approval::Deny {
        return ToolResult::fail(format!("tool '{}' is blocked", tool.name()));
    }
    let result = tool.run(args, env).await;
    env.emit(ToolEvent::Result { ok: result.success }).await;
    result
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_string();
    }
    let mut truncated: String = value.chars().take(max_chars).collect();
    truncated.push_str("\n[truncated]");
    truncated
}

fn search_mcp_tools_schema() -> ToolSchema {
    ToolSchema::new(
        SEARCH_MCP_TOOLS,
        "Search approved read-only scientific database tools by capability.",
        serde_json::json!({
            "type": "object",
            "properties": {
                "query": { "type": "string" },
                "limit": { "type": "integer", "minimum": 1, "maximum": 10 }
            },
            "required": ["query"]
        }),
    )
}

fn use_mcp_tool_schema() -> ToolSchema {
    ToolSchema::new(
        USE_MCP_TOOL,
        "Call an approved read-only scientific database tool found by search_mcp_tools.",
        serde_json::json!({
            "type": "object",
            "properties": {
                "tool_name": { "type": "string" },
                "tool_input": { "type": "object", "additionalProperties": true }
            },
            "required": ["tool_name", "tool_input"]
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;

    struct DeferredTool;

    #[async_trait]
    impl Tool for DeferredTool {
        fn name(&self) -> &str {
            "hidden_database"
        }

        fn schema(&self) -> ToolSchema {
            ToolSchema::new(self.name(), "hidden", serde_json::json!({"type": "object"}))
        }

        fn defer_schema(&self) -> bool {
            true
        }

        async fn run(&self, _args: &Value, _env: &dyn ToolEnv) -> ToolResult {
            ToolResult::ok("called")
        }
    }

    struct AllowEnv;

    #[async_trait]
    impl ToolEnv for AllowEnv {
        async fn confirm(&self, _message: &str) -> bool {
            false
        }

        async fn emit(&self, _event: ToolEvent) {}
    }

    #[tokio::test]
    async fn deferred_tools_require_the_public_dispatcher() {
        let mut registry = Registry::empty();
        registry.add(Box::new(DeferredTool));
        let direct = registry
            .run("hidden_database", &serde_json::json!({}), &AllowEnv)
            .await;
        assert!(!direct.success);
        let dispatched = registry
            .run(
                USE_MCP_TOOL,
                &serde_json::json!({
                    "tool_name": "hidden_database",
                    "tool_input": {}
                }),
                &AllowEnv,
            )
            .await;
        assert!(dispatched.success);
    }
}
