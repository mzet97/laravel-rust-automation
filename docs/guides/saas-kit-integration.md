# Embedding in Laravel Rust SaaS Kit

**Laravel Rust Automation** embeds directly into any Laravel for Rust host application (including **Laravel Rust SaaS Kit**) via `AutomationServiceProvider` (`src/embedded/mod.rs`) without duplicate authentication, circular dependencies, or internal HTTP calls (`SPEC-006`).

## Integration Steps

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
