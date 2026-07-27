//! Minimal tool execution environment for the public read-only service.

use async_trait::async_trait;

#[derive(Debug, Clone)]
pub enum ToolEvent {
    Invocation {
        category: &'static str,
        name: String,
    },
    Result {
        ok: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approval {
    Allow,
    Deny,
}

#[async_trait]
pub trait ToolEnv: Send + Sync {
    async fn confirm(&self, message: &str) -> bool;

    async fn approval_mode(&self, _tool: &str) -> Approval {
        Approval::Allow
    }

    async fn emit(&self, event: ToolEvent);
}

#[derive(Debug, Clone)]
pub struct ToolResult {
    pub success: bool,
    pub content: String,
    pub image: Option<ImageData>,
}

#[derive(Debug, Clone)]
pub struct ImageData {
    pub mime: String,
    pub data_url: String,
    pub label: String,
}

impl ToolResult {
    pub fn ok(content: impl Into<String>) -> Self {
        Self {
            success: true,
            content: content.into(),
            image: None,
        }
    }

    pub fn fail(content: impl Into<String>) -> Self {
        Self {
            success: false,
            content: content.into(),
            image: None,
        }
    }
}
