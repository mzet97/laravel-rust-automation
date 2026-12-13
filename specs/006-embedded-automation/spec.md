# SPEC-006: M6 — Embedded Automation & SaaS Kit Integration

- **Status:** APPROVED
- **Milestone:** M6
- **Updated:** 2026-12-13

## 1. Objective & Scope
Enable host Laravel for Rust applications (specifically **Laravel Rust SaaS Kit** without modifying its repository or creating circular dependencies) to embed Automation natively via `AutomationServiceProvider`, reusing host authentication, tenant context, RBAC, domain actions, audit logs, usage metering, and billing entitlements in-process without duplicate authentication or internal HTTP calls.

## 2. Requirements
- `FR-601`: `AutomationServiceProvider` implements `laravel::foundation::ServiceProvider`, registering embedded configuration, `EmbeddedAutomationEngine` singleton, and embedded API routes.
- `FR-602`: Host adapter traits (`HostRbacMapper`, `HostAuditSink`, `HostUsageMeter`, `HostEntitlementChecker`, `HostDomainAction`) allow in-process integration with host applications.
- `FR-603`: `DomainActionNode` adapts any `HostDomainAction` into a first-class `AutomationNode` executable inside DAGs with tenant context and zero internal HTTP hops.
- `FR-604`: Provide a complete, executable Restaurant ERP SaaS Kit integration example (`OrderCreated -> CheckInventory -> IF InventoryAvailable -> CreateKitchenOrder -> NotifyKitchen -> UpdateOrderStatus ELSE CreatePurchaseRequest -> NotifyManager`).
- `SEC-601`: Embedded execution enforces host RBAC (`Permission::WorkflowsExecute`) and host entitlements fail-closed before executing any node, and propagates `HostPrincipal.organization_id` into every domain action.

## 3. Acceptance Criteria
- `AC-601`: A host `Application` mounting `AutomationServiceProvider` boots cleanly, serves embedded catalog routes, and executes workflows without a second auth system.
- `AC-602`: The Restaurant ERP workflow executes both branches (`inventory available` and `inventory depleted`) in-process via `HostDomainAction`, recording audit events and integer usage counters in host adapters.
- `AC-603`: Host entitlement denial and insufficient RBAC role fail closed before executing any domain action.
