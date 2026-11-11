# Studio

Studio lets you change a web application by talking about its interface. It is a
library (`rcode-studio`), a set of HTTP endpoints and a panel in the webview. The agent
never edits the real project while Studio is active.

## Workflow

1. Open a session and press **Studio**.
2. R-Code copies the workspace to
   `$XDG_CACHE_HOME/rcode/workspaces/<hash>/studio-<id>/`, excluding `.git`,
   `node_modules`, `target`, `.env`, keys, caches and symlinks.
3. A dedicated preview server starts on a random loopback port with its own 256-bit
   token. Static files are served from `dist/` when present, else the workspace root.
   If the project needs a dev server, provide an explicit command and port before
   starting; Studio runs it in the copy and proxies it.
4. Click an element in the preview. The injected inspector posts a minimal selection
   (`tag`, `id`, `classes`, text, box, viewport, URL) to the shell, which stores it.
5. Add annotations. They are data, not instructions.
6. Send a prompt. The server injects a short Studio context (workspace, one-line
   selection, recent annotations) into the system prompt and runs the agent with the
   isolated copy as its workspace.
7. Review the diff. **Merger** requires a second click; the server requires
   `confirm: true` and a permission approval from the agent side. Touched files are
   backed up under `.rcode-backup/<timestamp>/`.
8. **Fermer** stops the preview and the dev server, and removes the studio state.

## HTTP API

| Method | Path | Purpose |
|---|---|---|
| POST | `/api/studio/{sessionId}/start` | copy project, start preview (`{command?, port?}`) |
| GET | `/api/studio/{sessionId}` | state, preview URL, annotations, selection |
| POST | `/api/studio/{sessionId}/stop` | stop preview/dev server |
| POST | `/api/studio/{sessionId}/selection` | store inspector selection |
| POST | `/api/studio/{sessionId}/annotation` | add `{note, priority, selection?}` |
| GET | `/api/studio/{sessionId}/annotations` | list annotations |
| GET | `/api/studio/{sessionId}/diff` | diff isolated copy vs source |
| POST | `/api/studio/{sessionId}/merge` | `{confirm: true}` required |

All routes require the R-Code session token. The preview port additionally requires
its own per-studio token.

## Agent tools

Available only when the session has an active Studio state:

- `studio_context` — workspace, selection, annotations (read-only);
- `studio_diff` — changes vs source (read-only);
- `studio_preview` — preview URL and upstream;
- `studio_annotate` — attach a note;
- `studio_merge` — requires `confirm: true` **and** a permission approval.

`studio_inspect`, `studio_screenshot`, `studio_apply` and `studio_missions` are not
implemented yet; screenshots would require a browser automation dependency and are
deliberately absent rather than mocked.

## Security

- The preview is served in a sandboxed iframe (no top navigation) and has no Tauri
  IPC access.
- HTML is token-checked; the inspector script is injected inline, not fetched from a
  public path.
- The agent is confined to the isolated copy by `RunOptions.workspace`; path
  confinement still applies.
- Merge is never automatic and always leaves a local backup.
- Selection data is capped to a one-line summary plus a small element descriptor; the
  DOM, CSS and screenshots never enter the prompt by default.

## Limitations

- Dev-server startup is explicit (`command` + `port`). Automatic package-manager
  detection and port scanning are not implemented.
- No HMR websocket proxy yet.
- Missions (objective + snapshots + tests) are stored as a table but not exposed.
- The preview proxy is HTTP only.
