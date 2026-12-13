# Third-Party Notices & License Compliance

**Laravel Rust Automation** is original software distributed under the standard **MIT License** ([LICENSE](LICENSE)).

> Independent project. No official affiliation, certification, or endorsement by the Laravel team is claimed.
> No code, visual assets, documentation, or proprietary features from n8n or any Sustainable Use / BSL / AGPL licensed product are included.

## License Policy
Automated license verification is enforced via `cargo deny check licenses bans sources` ([deny.toml](deny.toml)). Only permissive, MIT-compatible open-source licenses are permitted (`MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `ISC`, `Unicode-3.0`, `Zlib`, `BSL-1.0`, `CC0-1.0`, `CDLA-Permissive-2.0`, `OpenSSL`).

## Direct Rust Dependencies
| Crate | License | Purpose |
|---|---|---|
| `laravel-rust` (`0.3.x`) | MIT | Primary web, ORM, queue, durable workflow, scheduler, auth, mail, and Inertia framework |
| `tokio` | MIT | Async runtime and TCP/timer primitives |
| `serde` / `serde_json` | MIT OR Apache-2.0 | Declarative workflow JSON serialization |
| `totp-rs` | MIT | RFC 6238 TOTP MFA generation and verification |
| `hmac` / `sha2` / `subtle` / `hex` / `base64` | MIT OR Apache-2.0 | Constant-time webhook HMAC-SHA256, recovery code hashing, WASM base64 decoding |
| `cronexpr` | Apache-2.0 | Timezone-aware Vixie cron parsing and next-run calculation |
| `tokio-postgres` / `redis` | MIT OR Apache-2.0 / BSD-3-Clause | External read-only PostgreSQL and allowlisted Redis connectors |
| `regex` | MIT OR Apache-2.0 | Linear-time ReDoS-safe regular expression node |
| `thiserror` / `tracing` / `mimalloc` | MIT OR Apache-2.0 | Typed errors, structured logging, allocator |

## Direct Frontend Build/Test Dependencies (Not Required at Production Runtime)
| Package | License | Purpose |
|---|---|---|
| `react` / `react-dom` | MIT | Automation Studio UI |
| `@inertiajs/react` | MIT | Server-driven SPA navigation |
| `@xyflow/react` | MIT | Visual DAG canvas (`Automation Studio`) |
| `tailwindcss` | MIT | Design system styling |
| `vite-plus` / `typescript` | MIT / Apache-2.0 | Build-time asset compilation and strict type checking |
| `@playwright/test` | Apache-2.0 | Automated end-to-end browser verification |
