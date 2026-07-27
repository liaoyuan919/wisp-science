//! Minimal stdio JSON-RPC MCP client for the public bio-tools process.
//!
//! Launch a server with [`McpClient::launch`], enumerate its tools with
//! [`McpClient::tools_list`] and dispatch calls through [`McpClient::tool_call_rich`].

pub mod client;

pub use client::{McpCallResult, McpClient, RemoteTool};
