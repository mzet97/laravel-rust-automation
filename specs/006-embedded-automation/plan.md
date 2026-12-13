# Plan — SPEC-006: M6 Embedded Automation & SaaS Kit Integration

1. Implement `src/embedded/mod.rs` with `EmbeddedAutomationConfig`, `HostPrincipal`, `HostRbacMapper`, `HostAuditSink`, `HostUsageMeter`, `HostEntitlementChecker`, `HostDomainAction`, `DomainActionNode`, `EmbeddedAutomationEngine`, and `AutomationServiceProvider`.
2. Export `pub mod embedded;` in `src/lib.rs`.
3. Create runnable `examples/saas_kit_erp.rs` demonstrating the full Restaurant ERP workflow from Master Prompt §27.
4. Write `tests/embedded_saas_kit.rs` testing `AC-601`–`AC-603` on a real `laravel::Application` host mounting `AutomationServiceProvider`.
