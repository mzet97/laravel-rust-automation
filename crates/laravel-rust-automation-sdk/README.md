# `laravel-rust-automation-sdk`

Framework-agnostic, 100% MIT open-source Rust SDK for **Laravel Rust Automation**.

Embed declarative DAG workflows, bounded safe `{{ ... }}` expressions (zero `eval`), typed fail-closed RBAC, custom `AutomationNode` / `HostDomainAction` adapters, audit sinks, integer usage metering, entitlement checks, and n8n workflow import directly inside **Laravel Rust SaaS Kit** (any `laravel-rust` version) or any Rust application — with zero framework version lock-in and zero internal HTTP loopback calls.

## Quick Example

```rust
use std::sync::Arc;
use laravel_rust_automation_sdk::prelude::*;
use serde_json::json;

let engine = EmbeddedEngineBuilder::new()
    .build();

let principal = HostPrincipal {
    user_id: 1,
    organization_id: 42,
    host_role: "owner".to_string(),
};
```

## License

Standard MIT License — no royalties, no commercial restrictions, no DRM.
