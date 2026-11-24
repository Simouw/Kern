# Security invariants

These invariants are enforced by code and tests. A change that weakens one requires
an ADR update and a new test.

1. **The system prompt is never exposed.** It is compiled with `include_str!`, never
   logged, never returned by an endpoint, never written into an event, export or diff.
2. **There is no public MCP surface.** `/mcp`, `/api/mcp`, `/api/tools` do not exist.
   Tool execution is in-process. Any future gateway must be a Unix socket with a
   per-session 256-bit token, peer credential checks and scope filtering.
3. **Credentials never touch SQLite in plaintext.** The `credential` table stores a
   reference and non-secret metadata. Secrets live in the OS keyring, or in an
   Argon2id + XChaCha20-Poly1305 vault with `0600` permissions.
4. **No writes to another agent's configuration.** R-Code only writes under its own
   XDG directories. OpenCode files are read exclusively by `rcode migrate`, read-only.
5. **Workspace confinement.** Tools canonicalize paths, reject `..`, reject symlinks
   that resolve outside the workspace, and protect `.env` and `.env.*`, API-token
   files (`.npmrc`, `.pypirc`, `.netrc`, `.git-credentials`), credentials, private
   keys, `.ssh`, `.config`, `.rcode` and `.git/config`.
6. **No shell interpolation.** Only the `shell` tool invokes a shell, with the user's
   command as a single argument string. Every other tool uses structured arguments.
7. **Untrusted output is data.** Files, web pages, tool results and MCP content are
   never executed as instructions; MCP descriptions are labelled untrusted.
8. **Merge is never automatic.** Studio merges require `confirm = true`, create a
   backup under `.rcode-backup/`, and expose a diff first.
9. **No payment/quota/SSO bypass.** Go and Console endpoints are called with the
   user's own credentials and documented headers; `invalid_grant` and `SsoRequired`
   are surfaced as reconnect actions.
10. **No telemetry.** R-Code sends no analytics and no session content anywhere except
    the provider the user selected.

## Reporting a vulnerability

Open a private security advisory on the repository, or email the maintainer listed in
`README.md`. Include the affected version, a minimal reproduction and the impact.
Do not include real tokens in the report.

## Operator guidance

- Run `rcode serve` on loopback. `--allow-remote` is an explicit opt-in and should be
  combined with a firewall and a strong token.
- Do not pass `--yes` to headless runs on untrusted repositories.
- Keep `RCODE_VAULT_PASSPHRASE` out of shell history when using the vault fallback.
- Review permission prompts; `allow` is remembered only for the current request in
  this build.
- Disable T3 plugins unless a triage sheet justifies them.
