# Architecture Overview

**Laravel Rust Automation** is a modular monolith built on **Rust** and **Laravel for Rust (`laravel-rust 0.3.0`)**. HTTP servers, durable workflow workers, and the cron scheduler share one compiled Rust binary and one PostgreSQL database with zero Node.js runtime dependency in production.

```mermaid
flowchart TD
    UI["Automation Studio (React + TypeScript + React Flow + Inertia)"] --> HTTP["Laravel Rust HTTP & API Layer"]
    CLI["automation:* Native Console CLI"] --> CORE
    EXT["Webhooks (HMAC) / Cron Scheduler / Domain Events"] --> CORE

    subgraph CORE["Automation Core (Rust Modular Monolith)"]
        AUTH["Auth + Mandatory TOTP MFA + Typed RBAC + TenantContext"]
        VAL["DAG Graph Validator (Kahn Sort) + Bounded Expression Engine"]
        REG["Node Registry (48+ Built-in Nodes + Rust SDK Extensions)"]
        WF["ExecuteAutomation (Native laravel::workflow Durable Engine)"]
        SEC["DNS-Pinned SSRF Guard + Encrypted Credential Vault + WASM Sandbox"]
        AI["AI Provider Layer + Guardrailed Agent + Draft-Only AI Builder"]
        EMB["AutomationServiceProvider (In-Process SaaS Kit Embedded Mode)"]
    end

    HTTP --> AUTH --> VAL --> WF
    WF --> REG
    REG --> SEC
    REG --> AI
    WF --> PG[("PostgreSQL 17 (Source of Truth)")]
    WF --> RD[("Redis 7 (Cache / Queues / Connector)")]
```

## Deployment Modes
1. **Standalone**: Complete multi-tenant web application, visual studio, vault, webhooks, schedules, and API.
2. **Embedded (`src/embedded/mod.rs`)**: Mounted inside any host Laravel for Rust app (including **Laravel Rust SaaS Kit**) via `AutomationServiceProvider`, sharing host auth, tenant context, RBAC, audit logs, integer usage metering, entitlements, and in-process `HostDomainAction` nodes with zero internal HTTP calls.
3. **Rust SDK (`src/automation/sdk.rs`)**: Programmatic graph validation, custom `AutomationNode` authoring, and `AutomationExtension` registration without UI requirements.
