# AGENTS.md

## Project Orientation

Wisp Science-THU is a headless, OpenAI-compatible life-science agent service for Qingxiaoda. Qingxiaoda owns the UI. This repository owns the Rust agent loop, six audited public Skills, deferred read-only scientific MCP dispatch, protocol handling, image safety, and container deployment.

## Repository Layout

- `crates/wisp-server/`: HTTP/SSE protocol, auth, queueing, readiness, image fetch policy, provider wiring.
- `crates/wisp-core/`: agent loop, retries, context, and headless output adapters.
- `crates/wisp-llm/`: model-provider protocol adapters.
- `crates/wisp-tools/`: minimal tool contracts and deferred read-only MCP registry.
- `crates/wisp-skills/`: strict loader and `search_skills`/`use_skill`.
- `crates/wisp-mcp/`: stdio JSON-RPC MCP client.
- `mcp-servers/bio-tools/`: vendored read-only scientific database server.
- `skills/`: exactly six reviewed public Skills.
- `deploy/`, `Dockerfile`: 1 GiB host / 768 MiB container deployment.

## Security Invariants

- The model-visible registry must contain exactly `search_skills`, `use_skill`, `search_mcp_tools`, and `use_mcp_tool`.
- Public Skills must declare `public: true`, a positive version, and exactly `allowed_tools: [search_mcp_tools, use_mcp_tool]`.
- Never add Shell, Python/R execution, SSH/WSL, file reads/writes, delegation, plugin installation, desktop configuration, keyring, SQLite, or arbitrary local MCP configuration.
- Only MCP tools with `readOnlyHint: true` may be registered. Reserved top-level names must fail startup.
- Never log user content, tool parameters, image URLs, or secrets.
- Image input remains HTTPS allowlist-only with no IP literals, redirects, incorrect MIME, or oversized bodies.
- Automated tests must not require API keys or real remote databases.

## Verification

```bash
cargo fmt --all -- --check
cargo test --workspace
cargo run -p wisp-mcp --example smoke
docker build --target test .
```

Update tests and documentation with every user-visible behavior change.
