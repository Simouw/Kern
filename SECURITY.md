# Security Policy

Kern handles workspace files, local shell execution, credentials, and loopback HTTP APIs. Please report security issues responsibly rather than opening a public issue.

## Reporting a vulnerability

- **GitHub**: open a **Private Security Advisory** under the repository's **Security** tab (`Simouw/Kern`).
- **GitLab**: open a **Confidential Issue** on `simolorotor/Kern`.

Include in your report:

- The affected Kern version or commit SHA
- Component (`kern-server`, `kern-tools`, `kern-auth`, `kern-plugin`, `kern-desktop`, `ui`, etc.)
- Minimal steps to reproduce and security impact

Do **not** attach real API keys, bearer tokens, vault passphrases, or private workspace secrets.

## Architecture & security invariants

Kern's trust boundaries, threat model, and regression tests are documented in:

- [`docs/SECURITY.md`](docs/SECURITY.md) — security invariants and operator guidance
- [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md) — threat model, mitigations, and residual risks
