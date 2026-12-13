# Plan — SPEC-005: M5 Integration SDK, Connectors & CLI

1. Expose locked crates (`base64`, `redis`, `regex`, `tokio-postgres`) in `Cargo.toml` (`--locked --offline` compatible).
2. Add `src/automation/sdk.rs` with `AutomationExtension`, global extension hook integrated into `NodeRegistry::with_builtin_nodes()`, and `prelude`, plus runnable example `examples/custom_node.rs`.
3. Add `OAuth2TokenBundle` + `refresh_oauth2_token` to `src/support/vault.rs`.
4. Implement `src/automation/integrations/mod.rs` with `EmailNode`, `PostgresQueryNode`, `RedisCommandNode`, `GitHubNode`, `SlackNode`, and `GoogleSheetsNode`, registered in `NodeRegistry::with_builtin_nodes()`.
5. Implement `src/console/automation_cli.rs` with all `automation:*` CLI commands.
6. Verify all `AC-501`–`AC-506` in `tests/sdk_connectors_and_cli.rs` against real PostgreSQL, real Redis, `laravel::mail::fake()`, and real local HTTP test servers.
