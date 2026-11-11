# Upstream reference

| Field | Value |
|---|---|
| Repository | `https://github.com/anomalyco/opencode` |
| Branch | `dev` |
| Version at time of writing | v2.2.7 (`opencode --version`) |
| Pinned commit | `611cee9d4b667b459f19ca0cbf6e76d8647535fb` |
| Cloned on | 2026-11-11 |
| License | MIT |
| Location | `vendor/opencode-reference/` (read-only, gitignored, never shipped) |

## How the reference is used

OpenCode is the **behavioural oracle**, not a runtime dependency and not code to copy.
R-Code extracts contracts (schema, routes, event shapes, storage layout, auth flow)
and reimplements them idiomatically in Rust. See `docs/PORTING.md` for the module map.

The pinned commit is recorded in `docs/upstream-sha.txt`. Re-cloning or updating the
reference requires a review of:

1. `packages/core/src/plugin/provider/opencode.ts` (Console/Go auth, config, skills);
2. `packages/core/src/usage-limits.ts` (Go meters and budgets);
3. `packages/core/src/database/migration/` (v2 storage layout);
4. `packages/server/src/` and `packages/protocol/src/groups/` (HTTP surface);
5. `packages/schema/src/session-message.ts` (message/part encoding).

Updating the pin is its own commit with a diff summary in this file.

## What is deliberately not reused

- OpenCode brand, logo, wordmark, icons and marketing copy.
- OpenCode's TypeScript implementation or its generated drizzle client.
- The user's OpenCode installation at runtime. Only `rcode migrate opencode` reads it,
  read-only, with explicit consent.

## Compatibility statement

R-Code is an independent client that is **compatible with** OpenCode v2 data and
Console endpoints where documented. It is not affiliated with or endorsed by OpenCode.
