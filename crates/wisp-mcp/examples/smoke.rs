//! Smoke test for wisp-mcp: launches the mock MCP server via `uv` and
//! round-trips tools/list + tools/call. Run with:
//!   cargo run -p wisp-mcp --example smoke

use wisp_mcp::McpClient;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mock = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("python")
        .join("mock_mcp_server.py");
    let args = vec![
        "run".into(),
        "--no-project".into(),
        "python".into(),
        mock.to_string_lossy().to_string(),
    ];
    let client = McpClient::launch("uv", &args).await?;

    let tools = client.tools_list().await?;
    println!("tools/list -> {} tool(s):", tools.len());
    for t in &tools {
        println!("  - {} : {}", t.name, t.description);
    }

    let args = serde_json::json!({ "text": "hello mcp" });
    let res = client.tool_call_rich(&tools[0].name, &args).await?;
    let content = res.text_content();
    println!(
        "tools/call echo -> success={} content={}",
        !res.is_error, content
    );
    assert!(!res.is_error);
    assert_eq!(content, "echo: hello mcp");
    println!("wisp-mcp smoke OK");
    Ok(())
}
