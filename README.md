# Wisp-THU-2.0

Wisp-THU-2.0 是面向清小搭的无界面生命科学智能体服务。2.0 在原有 OpenAI 兼容 API、六个审核过的科研 Skills 和只读生物数据库 MCP 调度之上，增加安全的科研图片、文本型 PDF/TXT/Markdown 输入，以及清小搭 `x_soda.attachments` 结果附件。

## 安全边界

模型只能看到四个顶层工具：

- `search_skills`
- `use_skill`
- `search_mcp_tools`
- `use_mcp_tool`

服务不包含桌面或网页 UI、CLI、SQLite、Shell、Python/R 执行器、SSH/WSL、文件工具、运行管理器、delegation、插件安装或用户自定义 Skill。`mcp_bio` 子进程仅提供带 `readOnlyHint` 的数据库查询工具。

## 六个公共 Skills

- `literature-review`
- `evidence-support`
- `evidence-counter`
- `concept-map`
- `research-proposal`
- `peer-review`

Agent 会按用户意图自动搜索和加载 Skill，无需在清小搭增加选择界面。每个 Skill 只允许 `search_mcp_tools` 和 `use_mcp_tool`，并要求引用本次数据库调用实际返回的 DOI、PMID、PMCID、稳定记录 ID 或 URL。

## API

仅公开：

- `GET /health`
- `GET /ready`
- `GET /v1/models`
- `POST /v1/chat/completions`

默认模型 ID 为 `wisp-thu-2.0`，`owned_by` 为 `wisp-science-thu`。聊天接口支持非流式和 SSE；SSE 依次输出 assistant role、reasoning/content、带 usage 和可选 `x_soda.attachments` 的结束帧，以及 `[DONE]`。未知 `model`、额外字段和不适用的历史 `tool` 消息会被忽略。

## 本地验证

```bash
cargo fmt --all -- --check
cargo test --workspace
cargo run -p wisp-mcp --example smoke
```

启动服务需要服务鉴权、文本模型和 NCBI 联系信息：

```bash
export WISP_SERVER_API_KEY="replace-with-long-random-token"
export WISP_API_URL="https://api.deepseek.com"
export WISP_API_KEY="provider-key"
export WISP_MODEL="deepseek-chat"
export WISP_NCBI_EMAIL="operator@example.com"
export WISP_RESOURCE_ROOT="$PWD"
export WISP_SKILLS_DIR="$PWD/skills"
cargo run -p wisp-server
```

## 图片

最后一条用户消息可包含 OpenAI `text`/`image_url` content parts，最多两张，每张最多 10 MiB。服务只拉取 `WISP_IMAGE_ALLOWED_HOSTS` 中的 HTTPS 域名，拒绝 IP、非 443 端口、重定向、错误 MIME 和内容签名不匹配。图片由独立视觉模型生成科学观察，再交给文本 Agent 使用 Skill 和数据库回答；失败时继续处理文本且明确说明限制，不保存或缓存附件。

## 文档与结果附件

最后一条用户消息还可包含一个清小搭 `file` content part。2.0 只读取 `file.url`，支持文本型 PDF、UTF-8 TXT 和 Markdown；单文件最多 10 MiB，PDF 最多使用前 60 页，提取文本最多 60,000 字符。`file_id`、扫描件 OCR、Word、Excel、PPT 和音频会被安全忽略并在回答中说明限制。服务不读取本地文件，也不保存用户附件。

使用科研 Skill 的完整回答会附带 Markdown 报告；调用科研数据库时还会附带来源 CSV。文件仅在内存中保留 5 分钟，并通过 `x_soda.attachments` 交给清小搭立即转存。连接探针、寒暄和 `max_tokens: 1` 请求不生成附件。

## 部署

2.0 使用独立的 `deploy-v2/`，不得覆盖原版 `deploy/`。复制 `deploy-v2/.env.example` 为 `deploy-v2/.env`，填写密钥、模型、清小搭附件 OSS 精确域名和 NCBI 联系信息，然后运行：

```bash
docker compose --env-file deploy-v2/.env -f deploy-v2/docker-compose.yml up -d
```

容器限制为 768 MiB，默认并发 1、候补 4、排队 8 秒。Caddy 继续使用现有 API 域名；原版部署目录和镜像保留用于回滚。

更多配置示例见 [`deploy-v2/.env.example`](deploy-v2/.env.example)。
