# syntax=docker/dockerfile:1.7

FROM rust:1.88-bookworm AS source
WORKDIR /src
COPY . .

FROM source AS test
RUN apt-get update \
    && apt-get install -y --no-install-recommends python3 python3-venv \
    && rm -rf /var/lib/apt/lists/*
RUN python3 -m venv /opt/wisp-venv \
    && /opt/wisp-venv/bin/pip install --no-cache-dir -r python/requirements-mcp.txt
ENV WISP_TEST_MCP_PYTHON=/opt/wisp-venv/bin/python
RUN cargo fmt --all -- --check
RUN cargo test --workspace
RUN cargo test -p wisp-server bundled_mcp_catalog_is_read_only_and_license_gated -- --ignored

FROM test AS builder
RUN cargo build --locked --offline --release -p wisp-server

FROM python:3.12-slim-bookworm AS runtime
COPY python/requirements-mcp.txt /tmp/requirements-mcp.txt
RUN pip install --no-cache-dir -r /tmp/requirements-mcp.txt \
    && rm /tmp/requirements-mcp.txt

RUN addgroup --system --gid 10001 wisp \
    && adduser --system --uid 10001 --ingroup wisp --home /nonexistent --no-create-home wisp
WORKDIR /app
COPY --from=builder /src/target/release/wisp-server /usr/local/bin/wisp-server
COPY mcp-servers/bio-tools /app/mcp-servers/bio-tools
COPY python/mcp_domain_smoke.py /app/python/mcp_domain_smoke.py
COPY skills/concept-map /app/skills/concept-map
COPY skills/evidence-counter /app/skills/evidence-counter
COPY skills/evidence-support /app/skills/evidence-support
COPY skills/literature-review /app/skills/literature-review
COPY skills/peer-review /app/skills/peer-review
COPY skills/research-proposal /app/skills/research-proposal

ENV WISP_BIND=0.0.0.0:8080 \
    WISP_RESOURCE_ROOT=/app \
    WISP_SKILLS_DIR=/app/skills \
    WISP_PYTHON=python3 \
    PYTHONDONTWRITEBYTECODE=1 \
    WISP_PUBLIC_MODEL=wisp-thu-2.0 \
    WISP_MAX_CONCURRENT=1 \
    WISP_MAX_QUEUED=4 \
    WISP_QUEUE_TIMEOUT_SECS=8 \
    WISP_MAX_IMAGES=2 \
    WISP_MAX_IMAGE_BYTES=10485760 \
    WISP_IMAGE_FETCH_TIMEOUT_SECS=10 \
    WISP_MAX_ATTACHMENT_BYTES=10485760 \
    WISP_MAX_ATTACHMENT_CHARS=60000 \
    WISP_MAX_PDF_PAGES=60 \
    WISP_PDF_PARSE_TIMEOUT_SECS=10 \
    WISP_ATTACHMENT_TTL_SECS=300 \
    WISP_ATTACHMENT_CACHE_BYTES=8388608 \
    WISP_REQUEST_TIMEOUT_SECS=110 \
    WISP_TOOL_TIMEOUT_SECS=60 \
    RUST_LOG=wisp_server=info

USER wisp
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s --retries=3 \
    CMD ["python3", "-c", "import urllib.request; assert urllib.request.urlopen('http://127.0.0.1:8080/ready', timeout=3).status == 200"]
ENTRYPOINT ["/usr/local/bin/wisp-server"]
