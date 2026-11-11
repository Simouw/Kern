# Migrating from OpenCode

```bash
rcode migrate opencode --dry-run
rcode migrate opencode --apply
```

## Source files

| File | Use |
|---|---|
| `~/.local/share/opencode/opencode.db` | projects, sessions, messages, parts |
| `~/.config/opencode/opencode.json` | detected and reported only (manual config import) |
| `~/.config/opencode/cli.json` | not read in this build |
| `~/.local/share/opencode/auth.json` | not read; legacy credentials require re-login |

Override with `--source <path>`. The database is opened with
`SQLITE_OPEN_READ_ONLY` and is never modified.

## What is imported

- `project` → `project` + `project_directory`;
- `session_v2` → `session_v2`, flagged **`read_only = 1`**;
- `session_message` → `session_message`, preserving `seq` and timestamps;
- message content in `session_message.data`:
  - `user.text` → text part;
  - `assistant.content[]` → text, reasoning and tool parts;
  - `system`/`synthetic.text` → text part;
- `session_part` rows when present, de-duplicated by `(message_id, ordinal)`.

Ids and timestamps are preserved. Session summaries, titles and costs are kept when
present.

## What is not imported

- **Credentials.** Their count is reported, but secrets are never read or copied.
  Reconnect providers with `rcode auth login <provider>`; the new tokens land in the
  OS keyring or encrypted vault.
- **Provider/MCP configuration.** The OpenCode config file is detected and printed.
  Automatic mapping is deliberately deferred: provider schemas differ and a wrong
  mapping could route prompts to an unintended endpoint. Copy the relevant blocks
  into `~/.config/rcode/config.json` or `rcode.json` manually.
- **v1 databases.** Run OpenCode's own migration first; the importer detects the v1
  `session` table and tells you.
- **OpenCode snapshots, shares, jobs and schedules.** Not part of the first import.

## Read-only sessions

Imported sessions refuse to run until adopted:

```bash
# UI: session header → Adopter
curl -X POST -H "authorization: Bearer $TOKEN" \
  http://127.0.0.1:4096/api/session/<id>/adopt
```

Adoption clears `read_only` and emits `session.updated`. It does not modify OpenCode.

## Recovery

The destination database is only written to. If an import is wrong, delete the
R-Code database (`~/.local/share/rcode/rcode.db` or `--db <path>`) and re-run. No
backup of the source is created because the source is never touched.
