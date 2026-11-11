# Porting map

Contracts are extracted from the pinned OpenCode commit
(`docs/UPSTREAM.md`) and reimplemented in Rust. This file records what was read,
where it landed, and how it is tested.

| OpenCode module | Contract extracted | R-Code crate / file | Tests | Status |
|---|---|---|---|---|
| `packages/schema/src/identifier.ts` | prefixed, sortable IDs (`ses_`, `msg_`, `prt_`) | `rcode-schema/src/lib.rs` | `ids_are_prefixed_and_sortable` | Done |
| `packages/schema/src/session-message.ts` | user/assistant messages, content parts (text, reasoning, tool), tool state | `rcode-schema/src/message.rs` | schema tests | Done |
| `packages/schema/src/permission.ts` | allow/ask/deny, ordered rules | `rcode-schema/src/permission.rs`, `rcode-core/src/permission.rs` | wildcard, precedence, confinement | Done |
| `packages/schema/src/config.ts` | model, agents, permissions, MCP, providers | `rcode-schema/src/config.rs` | config parse/merge tests | Partial |
| `packages/core/src/database/migration/20260804233008_*` | `session_v2`, `session_message`, indexes | `rcode-storage/src/migrations.rs` | storage tests | Done |
| `packages/core/src/database/schema.gen.ts` | `project`, `session_part`, `event`, `blob`, `credential` | `rcode-storage/src/migrations.rs` | storage tests | Done |
| `packages/core/src/database/migration.ts` | append-only migration table | `rcode-storage/src/migrations.rs` | open store | Done |
| `packages/core/src/bus.ts` | typed event stream | `rcode-core/src/bus.rs`, `rcode-schema/src/event.rs` | storage + server tests | Done |
| `packages/core/src/session/runner/` | step loop, streaming events, tool settlement | `rcode-agent/src/run.rs` | scripted model tests | Partial (no retry policy yet) |
| `packages/core/src/session/compaction.ts` | threshold, keep recent | `rcode-agent/src/compaction.rs` | unit | Partial (no summary call) |
| `packages/core/src/session/inbox.ts` | queued follow-up prompts | — | — | Planned |
| `packages/core/src/session/revert.ts`, `snapshot.ts` | file snapshots, revert | — | — | Planned |
| `packages/core/src/permission.ts` | evaluate + interactive ask | `rcode-core/src/permission.rs`, `rcode-server/src/api.rs` | permission + agent tests | Done |
| `packages/core/src/agent.ts` | primary/subagent registry | `rcode-core/src/agents.rs` | registry tests | Done |
| `packages/core/src/tool/plugin/*` | read/write/edit/patch/glob/grep/shell | `rcode-tools/src/fs.rs`, `shell.rs` | tools tests | Done |
| `packages/core/src/models-dev.ts` | catalog + fallback snapshot | `rcode-provider/src/catalog.rs`, `data/models.json` | catalog tests | Done |
| `packages/core/src/plugin/provider/opencode.ts` | device flow, refresh, orgs, config, SSO, skills | `rcode-auth/src/console.rs` | parse/URL/org tests | Partial (runtime config application) |
| `packages/core/src/session/model-request.ts` | gateway attribution headers (`x-opencode-session`, affinity, project, client) | `rcode-provider/src/{openai,anthropic}.rs` | provider tests + live routing probe | Done |
| `packages/core/src/usage-limits.ts` | Go rolling/weekly/monthly + budgets | `rcode-auth/src/console.rs` | parse tests | Done |
| `packages/core/src/credential.ts` | credential metadata + secret reference | `rcode-auth/src/credential.rs`, `rcode-storage` `credential` | vault/manager tests | Done |
| `packages/core/src/mcp/client.ts`, `stdio.ts`, `connection.ts` | JSON-RPC handshake, tools, resources, prompts; stdio + streamable HTTP | `rcode-mcp/src/lib.rs` | stdio + HTTP mock servers | Partial (OAuth discovery planned) |
| `packages/server/src/routes.ts` | REST groups, SSE | `rcode-server/src/{lib,api,events}.rs` | `tests/api.rs` | Partial (subset of groups) |
| `packages/protocol/src/api.ts` | wire casing (`camelCase`) | `rcode-schema` serde attrs | server tests | Done |
| `packages/app/src/*` | home, sidebar, session, composer, settings | `ui/src/*` | build + screenshot | Partial |
| `packages/session-ui/src/timeline/*` | timeline, tool cards, reasoning | `ui/src/components/Timeline.tsx` | build | Done |
| `packages/desktop/src/*` | Tauri shell | — | — | Planned |

## Porting rules applied

1. **Contracts, not lines.** SQL was copied where it is a data contract; TypeScript
   logic was rewritten.
2. **Wire casing is camelCase, storage is snake_case.** Conversions happen in the
   storage layer, not in the agent.
3. **OpenCode v2 message encoding is normative.** v2 writes text/tool content inside
   `session_message.data`; `session_part` is a newer side table. The importer reads
   both and de-duplicates by `(message_id, ordinal)`.
4. **No silent fallbacks.** Unsupported protocols return `ProviderError::Unsupported`
   with the protocol name; disabled MCP servers return `McpError::Disabled`.
5. **Each ported behaviour has a test that fails if the contract changes.**
