# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in **Laravel Rust Automation**, please report it responsibly via GitHub Security Advisories on `https://github.com/mzet97/laravel-rust-automation/security/advisories/new` (or contact the repository maintainer privately).

Please do **not** open public GitHub issues for undisclosed security vulnerabilities.

Include:
- Description of the vulnerability and affected component/route/node.
- Minimal reproducible proof of concept.
- Potential security impact (tenant isolation, SSRF, credential exposure, privilege escalation, etc.).

## Security Architecture

See [docs/security/threat-model.md](docs/security/threat-model.md) for the formal STRIDE + OWASP threat model, security invariants, and planned security controls across milestones.

## Supported Versions

During pre-1.0 development (`0.x`), security fixes are applied to the `main` branch.
