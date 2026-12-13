# Deployment, Operations, Backup & Troubleshooting Guide

## 1. Quick Production Deployment (Docker Compose)
The multi-stage [Dockerfile](../../Dockerfile) compiles the React/TypeScript frontend during the builder stage and outputs a minimal, **non-root** runtime image containing ONLY the compiled Rust binary and static assets — **zero Node.js runtime in production**.

```bash
cp .env.example .env
# Generate a strong APP_KEY and configure PostgreSQL/Redis passwords
docker compose up -d
```

### Processes Sharing One Binary
| Process | Command | Responsibility |
|---|---|---|
| HTTP Server | `laravel-rust-automation serve --host 0.0.0.0 --port 8000` | Web UI, API, Webhooks, `/health/live`, `/health/ready` |
| Queue / Workflow Worker | `laravel-rust-automation queue:work` | Executes `ExecuteAutomation` durable workflows (horizontally replicable) |
| Scheduler | `laravel-rust-automation schedule:work` | Runs `workflow:dispatch-schedules` (1m), `workflow:recover` (5m), `workflow:prune` (daily) |

## 2. Cloud & Infrastructure Notes
- **VPS / Bare Metal**: Run behind Caddy or Nginx with TLS termination; set `TRUSTED_PROXIES` and `TRUSTED_HOSTS`; run `serve`, `queue:work`, and `schedule:work` as `systemd` units with graceful `SIGTERM` shutdown.
- **Google Cloud Run / AWS ECS / Azure Container Apps**: Deploy the HTTP server as an autoscaling service and run dedicated always-on worker/scheduler instances (or Cloud Scheduler hitting an authenticated internal dispatch trigger) so durable cron schedules and workflow recoveries never sleep.
- **Health Endpoints**: `/health/live` (liveness, no DB) and `/health/ready` (readiness, verifies PostgreSQL connectivity).

## 3. Backup & Restore (PostgreSQL Source of Truth)
```bash
# Logical consistent backup
pg_dump --format=custom --no-owner "$DATABASE_URL" > automation_$(date +%Y%m%d_%H%M%S).dump

# Restore to a fresh database
pg_restore --clean --if-exists --no-owner --dbname="$DATABASE_URL" automation_YYYYMMDD_HHMMSS.dump
```
> **CRITICAL:** Back up `APP_KEY` (and any `APP_PREVIOUS_KEYS`) securely in your secret manager separately from database dumps. Encrypted `credential_versions` and `webhook_endpoints` secrets cannot be decrypted without `APP_KEY`.

## 4. Troubleshooting
- **Diagnostics**: Run `laravel-rust-automation automation:doctor` to verify PostgreSQL connectivity, `APP_KEY` encryption roundtrip, SSRF policy, and registered node count.
- **SSRF Blocked Local/Internal API**: Outbound connectors deny private/loopback/metadata IPs by default. For authorized self-hosted internal integrations, explicitly list the host/IP in `AUTOMATION_HTTP_ALLOWLIST` (never disable global SSRF checks).
- **Windows Corporate/Proxy TLS Root CA**: If `cargo` reports `schannel: SEC_E_UNTRUSTED_ROOT`, pass `--locked --offline` when using the local Cargo cache.
- **Stuck Workflows After Worker Crash**: Run `laravel-rust-automation workflow:recover` (automatically scheduled every 5 minutes).
