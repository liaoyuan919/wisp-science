//! Headless output adapters used by the public server.

pub trait Output: Send + Sync {
    fn assistant_text(&self, _delta: &str) {}
    fn reasoning(&self, _delta: &str) {}
    fn tool_result(&self, _name: &str, _ok: bool, _content: &str, _duration_ms: u64) {}
    fn usage(
        &self,
        _round: usize,
        _input: u64,
        _output: u64,
        _reasoning: u64,
        _cached: u64,
        _ctx_tokens: usize,
        _max_context: usize,
    ) {
    }
    fn context_warning(&self, _ctx_tokens: usize, _max_context: usize) {}
    fn confirm(&self, _message: &str) -> bool {
        false
    }
    fn approval_mode(&self, _tool: &str) -> wisp_tools::Approval {
        wisp_tools::Approval::Allow
    }
    /// The host can end evidence collection before the generic iteration cap.
    /// The public server uses this for explicit, server-owned tool budgets.
    fn should_finalize(&self) -> bool {
        false
    }
    fn on_message(&self, _message: &wisp_llm::Message) {}
    fn tool_event(&self, _event: &wisp_tools::ToolEvent) {}
}

pub struct NullOutput;
impl Output for NullOutput {}

pub struct ToolEnvAdapter<'a> {
    output: &'a dyn Output,
}

impl<'a> ToolEnvAdapter<'a> {
    pub fn new(_root: std::path::PathBuf, output: &'a dyn Output) -> Self {
        Self { output }
    }

    pub fn with_cancel(
        _root: std::path::PathBuf,
        output: &'a dyn Output,
        _cancel: &'a std::sync::atomic::AtomicBool,
    ) -> Self {
        Self { output }
    }
}

#[async_trait::async_trait]
impl wisp_tools::ToolEnv for ToolEnvAdapter<'_> {
    async fn confirm(&self, message: &str) -> bool {
        self.output.confirm(message)
    }

    async fn approval_mode(&self, tool: &str) -> wisp_tools::Approval {
        self.output.approval_mode(tool)
    }

    async fn emit(&self, event: wisp_tools::ToolEvent) {
        self.output.tool_event(&event);
    }
}

pub struct StreamSinkAdapter<'a> {
    output: &'a dyn Output,
    cancel: Option<&'a std::sync::atomic::AtomicBool>,
}

impl<'a> StreamSinkAdapter<'a> {
    pub fn new(output: &'a dyn Output) -> Self {
        Self {
            output,
            cancel: None,
        }
    }

    pub fn with_cancel(output: &'a dyn Output, cancel: &'a std::sync::atomic::AtomicBool) -> Self {
        Self {
            output,
            cancel: Some(cancel),
        }
    }
}

impl wisp_llm::StreamSink for StreamSinkAdapter<'_> {
    fn on_text(&mut self, delta: &str) {
        self.output.assistant_text(delta);
    }

    fn on_reasoning(&mut self, delta: &str) {
        self.output.reasoning(delta);
    }

    fn on_tool_call(&mut self, _index: usize, _name: &str, _arguments: &str) {}

    fn on_usage(&mut self, _usage: wisp_llm::Usage) {}

    fn is_cancelled(&self) -> bool {
        self.cancel
            .is_some_and(|cancel| cancel.load(std::sync::atomic::Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use wisp_llm::StreamSink;

    #[test]
    fn stream_sink_adapter_polls_cancel_flag() {
        let output = NullOutput;
        let flag = AtomicBool::new(false);
        let sink = StreamSinkAdapter::with_cancel(&output, &flag);
        assert!(!sink.is_cancelled());
        flag.store(true, Ordering::Relaxed);
        assert!(sink.is_cancelled());
    }
}
