# Embedding in Laravel Rust SaaS Kit

**Laravel Rust Automation** embeds directly into any Rust or Laravel for Rust host application (including **Laravel Rust SaaS Kit** on `laravel-rust 0.1+`) via the zero-framework-dependency **`laravel-rust-automation-sdk`** crate (`crates/laravel-rust-automation-sdk`) or via `AutomationServiceProvider` (`src/embedded/mod.rs`) without duplicate authentication, circular dependencies, or internal HTTP calls (`SPEC-006`).

## Framework-Agnostic SDK Integration (`laravel-rust-automation-sdk`)

For host applications pinned to any `laravel-rust` version (such as `Laravel_Rust_SaaS_Kit` on `laravel-rust 0.1`), add `laravel-rust-automation-sdk` to `Cargo.toml` and wire your domain models directly in-process:

```rust
use std::sync::Arc;
use laravel_rust_automation_sdk::prelude::*;

let engine = EmbeddedEngineBuilder::new()
    .with_domain_action(Arc::new(CreateProjectDomainAction { actor_user_id }))
    .with_domain_action(Arc::new(ListProjectsDomainAction))
    .build();

let result = engine
    .execute_in_process(&principal, "SaaS Kit Onboarding Flow", &definition, input)
    .await?;
```

## Native `AutomationServiceProvider` Integration (`laravel-rust 0.3+`)

1. **Implement Host Domain Actions** (`HostDomainAction`):
   Wrap domain services (`CheckInventory`, `CreateKitchenOrder`, `NotifyKitchen`, `UpdateOrderStatus`, `CreatePurchaseRequest`, `NotifyManager`) directly in Rust so workflows invoke them in-process with the caller's `organization_id`.
2. **Connect Host Adapters**:
   - `HostRbacMapper` (default maps `owner`/`admin`/`developer`/`operator`/`viewer`)
   - `HostAuditSink` (writes automation events into the host audit table)
   - `HostUsageMeter` (increments integer usage counters for billing)
   - `HostEntitlementChecker` (enforces plan entitlements fail-closed before execution)
3. **Register `AutomationServiceProvider`** in `Application::configure().with_providers(...)`:

```rust
providers.add(
    AutomationServiceProvider::new()
        .with_domain_action(Arc::new(CheckInventory(state.clone())))
        .with_domain_action(Arc::new(CreateKitchenOrder(state.clone())))
        .with_audit_sink(host_audit)
        .with_usage_meter(host_meter)
        .with_entitlements(host_entitlements),
);
```

4. **Execute In-Process**:
   Resolve `EmbeddedAutomationEngine` from the Laravel container and call `engine.execute_in_process(&principal, name, &definition, payload)`.

See the verified end-to-end Restaurant ERP example in [examples/saas_kit_erp.rs](../../examples/saas_kit_erp.rs) and [tests/embedded_saas_kit.rs](../../tests/embedded_saas_kit.rs).
