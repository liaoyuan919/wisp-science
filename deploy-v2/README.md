# Wisp-THU-2.0.1 deployment

This directory is deliberately separate from the original `deploy/` directory.
On the server, copy it to `/opt/wisp-thu-2.0` and keep `/opt/wisp` unchanged.

## Start 2.0

1. Copy `.env.example` to `.env` and fill the existing service/model secrets and
   the exact Qingxiaoda OSS hostnames.
2. Stop the original stack in `/opt/wisp`.
3. Run `docker compose pull` and `docker compose up -d` in `/opt/wisp-thu-2.0`.
4. Verify `/health`, `/ready`, `/v1/models`, chat, PDF input, and attachment download.

Version 2.0.1 keeps tool-planning text private and publishes only the final
research answer. Retrieval is bounded by six database calls, eight agent
rounds, two consecutive database failures, and an 80,000-token context
threshold; each boundary reserves one final tool-free synthesis call.

## Roll back

Stop this Compose project, then start the unchanged Compose project in
`/opt/wisp`. Do not delete either directory, image, or environment file during
the acceptance window.
