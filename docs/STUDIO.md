# Studio

Studio is the tool surface attached to a coding session. It never owns the chat:
the agent stays the centre of Kern.

- **Design (Live)** — points at the running project and turns selections and
  comments into chat attachments.
- **Recrafter** — a read-only inventory of the project.

There is **no isolated copy and no merge**: both tools work on the real project
directory.

## Design (Live)

1. Start Studio: Kern serves the project directory (or an explicit dev server
   command + port) on a random loopback port with its own token. The static root
   is auto-detected in this order: `dist/`, `build/`, `out/`, `ui/dist/`,
   `.output/public/`, `public/build/`, then the project root. When none has an
   `index.html`, Studio asks for a dev-server command and port instead of showing
   a blank iframe.
2. Enable **selection mode** with the **Select** button in the Studio toolbar or
   `Ctrl+I`. The inspector is disabled by default. While it is on, a
   capture overlay blocks every page interaction (clicks, links, inputs, scroll,
   keyboard) so elements can be targeted precisely.
3. Clicking an element opens a **floating comment popover next to it**. Save,
   edit or delete the note there; numbered pins stay anchored to the element.
4. The annotation becomes a Studio attachment, visible as a chip in the composer
   and consumed on send.
5. The agent edits the real files. The preview reflects the next build/reload.

Attachments are the only Studio data that reaches the model. The DOM, CSS and
screenshots are not sent by default. The inspector UI follows the application
language (English or French).

## Recrafter

Scans the project without executing it: package manifest, lockfile, scripts,
framework detection, entry points, routes, components, assets. Every note carries
its limitation (no build, no install, no native IPC).

## HTTP API

| Method | Path | Purpose |
|---|---|---|
| POST | `/api/studio/{id}/start` | serve the project (`{command?, port?}`) |
| GET | `/api/studio/{id}` | state, preview URL, attachments, selection |
| POST | `/api/studio/{id}/stop` | stop preview/dev server |
| POST | `/api/studio/{id}/selection` | store inspector selection |
| GET/POST | `/api/studio/{id}/attachments` | list / create attachments |
| PATCH | `/api/studio/{id}/attachment/{attachmentId}` | edit an attachment |
| DELETE | `/api/studio/{id}/attachment/{attachmentId}` | remove an attachment |
| GET | `/api/studio/{id}/recrafter` | project inventory |

All routes require the Kern session token. The preview port requires its own
per-studio token.

## Agent tools

Available only when a Studio state exists:

- `studio_context` — project directory, selection, pending attachments;
- `studio_attachments` — list pending attachments;
- `studio_preview` — preview URL and upstream;
- `studio_annotate` — create an attachment (shown to the user, not applied);
- `recrafter_scan` — project inventory.

## Focus mode

The Studio header exposes focus (full-window preview), chat (drawer over the
preview), selection mode, refresh and close. `Ctrl+Shift+D` toggles Studio,
`Ctrl+Shift+E` toggles focus, `Ctrl+Shift+C` toggles the chat drawer and `Ctrl+I`
toggles selection mode.

## Security

- Preview is served in a sandboxed iframe, without Tauri IPC access.
- HTML is token-checked; subresources (CSS/JS) are authorized by a
  per-preview cookie or the page referer so the iframe can actually render.
- When previewing Kern itself, `/api` requests are proxied back to the main
  server with the session token (SSE excluded); other projects keep their own
  origin.
- Attachments are user data, not system instructions.
- `webfetch` still blocks loopback, private and link-local networks.

## Limitations

- v1 targets web renderers (HTML/CSS/JS, React/Vue/Svelte, Electron/Tauri
  renderers). Native UI (Qt, GTK, egui, JavaFX, games) is out of scope.
- No HMR websocket proxy yet. You can also point Studio at an already-running
  URL from the start panel (`http://localhost:5173`).
- Dev-server startup is explicit (`command` + `port`).
- A Rust/Tauri project with no web build shows a clear preview error; the native
  UI itself is not rendered in the Studio iframe.

## Missions

A mission is an isolated copy of the project with its own agent session and a
review diff. Create it from **More → Studio missions**. Running a mission uses
the current model/agent; the workspace stays isolated. Merge is explicit and
writes a backup under `.kern-backup/mission-<id>` before changing the project.
