# R-Code control room — static prototype

A dependency-free visual and interaction prototype of the proposed experience. It is **not** production UI and shares no code with `ui/src`; it exists to test the structure, density, vocabulary and states before implementation.

## Open it

```bash
cd docs/design/prototype
python3 -m http.server 4321
# then open http://127.0.0.1:4321/
```

Or open `index.html` directly in a browser; there are no external assets or network calls.

## What to try

| Action | Where |
|---|---|
| Triage the inbox | Default view. Click a row to open the session. |
| Approve / deny | The approval card in the session, or “Allow once” in the inbox. |
| Switch surfaces | Conversation / Changes / Preview tabs. |
| Toggle detail | Compact / Standard / Full in the surface bar. |
| Open the palette | `Ctrl/⌘ K` or the Search button. |
| Inspect the preview | Preview tab; the element inspector shows metadata and contrast. |
| Review a turn | Changes tab; file tree, diff, evidence, comment. |
| Mobile | Resize below 820 px; the rail becomes a bottom nav, the signal rail becomes a sheet in the spec (the prototype shows the compact layout). |

The prototype uses static data for the scenarios in [08 — Validation](../08-validation.md): one approval, one question, two working sessions, two turns to review, a long session, diff review, and preview selection.

## What it demonstrates

- **Inbox as the home**, with Needs you / Working / To review and inline decisions.
- **Session as a work record**: turns, activity groups, thought rows, file changes, evidence, summary.
- **Approval as a negotiation**: exact command, risk, cwd, scope, deny-with-note.
- **Queue visibility**: queued messages, steer badge, queue hint.
- **Signal rail**: status, current turn, context usage, queue, last turn, model/permissions.
- **Review surface**: file tree + diff + evidence + line comment.
- **Preview surface**: live canvas, selection box, measurement, element inspector, console error.
- **Command palette**: context-scoped groups, shortcuts, sessions/files.
- **Mobile**: single column, fixed composer, bottom navigation.

## What it does not demonstrate

- Real streaming, real files, real Git, real providers.
- The exact performance/virtualization behaviour.
- Full keyboard navigation (only palette arrows/Enter/Esc and detail controls are wired).
- The Review mobile layout in full; the production spec uses a unified diff with file accordions.
- Screenshot capture; the preview mock shows the intended metadata, not a real capture.
- The settings surface in depth; it is a structural placeholder.

## Design decisions to critique

1. **Rail + context + stage + signal**, rather than a permanent chat sidebar. Is the context panel useful on a session, or should tabs/palette replace it?
2. **No chat bubbles** for user prompts; a turn rule and a prompt block. Does the turn boundary read clearly enough?
3. **Turn summary** as a single line with evidence and actions. Is it too quiet for a failure? (Failures are separate, loud rows.)
4. **Approval default** risk-dependent: Allow once for low risk, Deny for destructive. Is that the right safety/default trade-off?
5. **Three-column density** at 1440; the signal rail collapses below 1280. Is 776 px enough for the conversation?
6. **Detail presets** instead of per-group toggles only. Does the global control conflict with local expansion?
7. **Preview hides context and signal** to give the canvas width. Is losing the session status acceptable, or should a compact status strip remain?
8. **Vocabulary**: Session / Turn / Review / Inbox / Preview. Does “Turn” translate well (“Tour” in French), or is “Run”/“Exchange” better?

## Files

- `index.html` — structure and content.
- `styles.css` — tokens, shell, components, responsive rules.
- `app.js` — view switching, palette, approval, detail, toast.

## Next validation step

Run the tasks in [08 — Validation](../08-validation.md) against this prototype with 6–8 participants, then replace the static shell with the real SolidJS components in P1. Keep the prototype screenshots (`docs/design/assets/prototype-*.png`) as the visual regression reference until production reaches parity.
