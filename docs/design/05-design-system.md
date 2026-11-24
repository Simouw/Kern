# 05 — Design system

The redesign keeps R-Code’s identity: **carbon and warm white, one mustard signal, hairlines, editorial display type, technical micro-labels, flat surfaces**. It tightens the system so the interface feels engineered rather than styled.

The system is defined as tokens and rules, not as a component gallery. Every value below should live in `ui/src/styles/tokens.css` (or the existing `revamp.css` variables) and be enforced by a small lint script.

---

## 1. Design intent

**The object:** a studio control desk. Carbon surfaces, a warm light on the work, precise labels, one signal lamp. Quiet until something needs a person.

**The rules that produce it:**

1. Neutral base ≥ 90% of the screen; mustard is a signal, not decoration.
2. Structure comes from 1 px rules and spacing, not cards and shadows.
3. One solid action per view: warm-white fill, carbon ink.
4. One display block per view; everything else is compact.
5. Numbers are equipment: tabular, right-aligned, no decorative units.
6. Motion is short, decelerating and rare; one continuous loop for “working”.
7. No gradients, glass, glow, neon, purple, or coloured shadows.
8. Every state has a text label, not only a colour.
9. If removing the most decorative element does not change the hierarchy, remove it.

---

## 2. Tokens

### 2.1 Surfaces

| Token | Value | Use |
|---|---|---|
| `--bg` | `#0e0f10` | App canvas, stage |
| `--side` | `#121314` | Rail, context panel |
| `--surface` | `#18191b` | Inputs, raised rows, code blocks |
| `--surface-2` | `#1f2123` | Hover, selected row, menu |
| `--surface-3` | `#282a2d` | Active control, pressed |
| `--surface-inset` | `#0b0c0d` | Code, diff, terminal output |
| `--border` | `#34373a` | Strong divider, input border |
| `--border-soft` | `#26282b` | Hairline separator |
| `--border-faint` | `#1d1f21` | Internal rule where a full border is too loud |

Use the smallest step that communicates hierarchy. Never use all five surfaces in one panel.

### 2.2 Text

| Token | Value | Use |
|---|---|---|
| `--text` | `#f2f1ed` | Primary text, values |
| `--text-dim` | `#b9bab7` | Secondary text, labels |
| `--text-faint` | `#818482` | Metadata, hints, disabled? |
| `--text-ghost` | `#5f6261` | Decorative only; never essential text |

`--text-faint` at 10 px is the minimum; prefer 11 px for metadata. Do not use `--text-ghost` for labels.

### 2.3 Accent and state

| Token | Value | Use |
|---|---|---|
| `--solid` | `#f1f0ea` | Primary button fill, active tab underline |
| `--on-solid` | `#111213` | Ink on solid |
| `--accent` | `#ddb867` | Brand mark, selection, active domain rule, focus |
| `--accent-ink` | `#2e2514` | Ink on accent fill |
| `--accent-soft` | `color-mix(in srgb, var(--accent) 10%, transparent)` | Selected row tint, chip tint |
| `--success` | `#74d39c` | Completed, verified |
| `--success-soft` | `color-mix(in srgb, var(--success) 10%, transparent)` | Success background |
| `--warning` | `#e8b975` | Needs approval, warning |
| `--warning-soft` | `color-mix(in srgb, var(--warning) 10%, transparent)` | Warning background |
| `--danger` | `#ff7b76` | Error, destructive |
| `--danger-soft` | `color-mix(in srgb, var(--danger) 10%, transparent)` | Error background |
| `--info` | `#9db8c9` | Rare informational link/secondary state |

Rules:

- Mustard is for brand, selection, active domain and focus. It is **not** a success or warning colour.
- Warning is more orange than mustard; never place them adjacent as if they mean the same thing.
- Error is coral, not pure red; destructive fills are soft, not saturated.
- Status colours are always paired with an icon and a label.
- Selection uses `--accent-soft` fill + 1 px `--accent` left rule, not a full mustard background.

### 2.4 Focus

```css
:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}
```

- On a warm-white button, the ring sits outside the button on the carbon background, so it remains visible.
- Never remove the outline without a replacement.
- Focus inside a text field uses the border + a 3 px soft ring, not the global outline, to avoid double rings.

### 2.5 Elevation

| Token | Value | Use |
|---|---|---|
| `--shadow-float` | `0 18px 54px rgb(0 0 0 / 55%), 0 0 0 1px rgb(255 255 255 / 4%)` | Palette, dialog, peek |
| `--shadow-menu` | `0 12px 32px rgb(0 0 0 / 55%), 0 0 0 1px rgb(255 255 255 / 5%)` | Menus, popovers |
| `--shadow-none` | `none` | Panels, cards, composer |

No shadow on the composer, context panel, signal rail, timeline or project cards. Depth comes from surface steps and hairlines.

### 2.6 Radius

| Token | Value | Use |
|---|---|---|
| `--r-xs` | `4px` | Chips, keycaps, tiny buttons |
| `--r-sm` | `6px` | Inputs, buttons, rows |
| `--r-md` | `8px` | Cards, code blocks, menus |
| `--r-lg` | `10px` | Panels, palette |
| `--r-xl` | `12px` | Dialogs, large overlays |
| `--r-full` | `999px` | Counts, status pills only |

Do not use pills for ordinary buttons. Nested radii are concentric: inner = outer − inset.

### 2.7 Spacing

4 px base. Allowed steps: `2, 4, 6, 8, 12, 16, 20, 24, 28, 32, 40, 48, 64`.

| Context | Value |
|---|---|
| Inline icon gap | 6 px |
| Control internal padding | 8–12 px |
| Row horizontal padding | 10–12 px |
| Panel padding | 16 px |
| Section gap | 24–32 px |
| Stage top/bottom | 20/24 px |
| Turn gap | 28 px |
| Activity row gap | 8 px |
| Prose ↔ activity | 14 px |

### 2.8 Layout

| Token | Value |
|---|---|
| `--rail` | `64px` |
| `--context` | `296px` (240–360 resizable) |
| `--signal` | `304px` (280–340 resizable) |
| `--header` | `60px` |
| `--surface-tabs` | `38px` |
| `--measure` | `760px` |
| `--stage-max` | `1080px` |
| `--control-sm` | `28px` |
| `--control-md` | `32px` |
| `--control-lg` | `36px` |
| `--row-sm` | `30px` |
| `--row-md` | `36px` |
| `--row-lg` | `44px` |

At 1440 px: 64 + 296 + 776 + 304 = 1440. At 1280 px the signal rail auto-collapses; at 1100 px the context panel becomes an overlay; at 760 px the mobile shell takes over.

### 2.9 Typography

**Families**

- UI: `"Inter Variable", "Inter", -apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif`
- Mono: `"JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, monospace`

Both should be **bundled** (self-hosted woff2 subsets, `font-display: swap`) because the current CSS references them without loading them. Fallback stacks keep the app usable if the assets fail. This is a deliberate correction: cross-platform metrics and the editorial voice depend on it.

**Scale**

| Role | Size | Line-height | Weight | Tracking |
|---|---:|---:|---:|---:|
| Display (Home/empty only) | `clamp(44px, 5.2vw, 76px)` | .92 | 600 | −.05em |
| Page title | `28px` | 1.1 | 600 | −.035em |
| Section title | `16px` | 1.35 | 600 | −.02em |
| Body / chat | `14px` | 1.62 | 400 | −.005em |
| Small body | `13px` | 1.55 | 400 | 0 |
| Control | `13px` | 1.4 | 550 | 0 |
| Micro-label | `10px` | 1.4 | 650 | +.12em, uppercase |
| Status label | `10px` | 1.3 | 650 | +.08em, uppercase |
| Mono code | `12px` | 1.55 | 400 | 0 |
| Diff | `12px` | 1.6 | 400 | 0 |
| Numbers | `13px` | 1.4 | 550 | tabular |

Rules:

- Max four sizes per view. The display is only for Home, empty states and onboarding; never inside a session.
- Prose max 76 ch (760 px at 14 px).
- Micro-labels 9–10 px are reserved for metadata; never for instructions or errors. Use 12–13 px for anything a user must read to act.
- All numbers in metrics, timers, token counts, costs and line stats use `font-variant-numeric: tabular-nums`.
- No italics in live UI. No gradient text. No text shadows.
- One family for UI; mono only for code, IDs, commands, diffs and micro-labels.

**Why not a new display face:** the identity is already strong through scale and tracking. Adding a second family would fragment the hierarchy and add weight. Inter at 600 with tight tracking reads editorial at display sizes and neutral at body sizes.

### 2.10 Icons

- 16 px default; 14 px in dense rows; 18 px in the rail; 20 px in empty states.
- Stroke 1.6; round caps/joins; no filled icons except the star, stop square and status dots.
- One concept, one icon. Do not use `columns` for both Studio and layout; do not use `grid` for both “all models” and “layout”.
- Status glyphs are distinct shapes: dot (idle), sweeping bars (working), shield (approval), question (answer), check (done), alert (failed), moon (archived/snoozed), lock (read-only).
- Icon-only buttons always have `aria-label` and a tooltip; tooltips include the shortcut when one exists.

---

## 3. Components

### 3.1 Rail item

```
┌────┐
│ ▣  │  ← 24 px icon, 40×40 hit area
└────┘
  INBOX   ← tooltip, not visible label
```

- 64 px rail; 40×40 item; 4 px radius; centered icon.
- Default: `--text-faint`; hover: `--text`, `--surface-2`; active: `--text`, `--accent` 2 px left rule.
- Badge: 16 px high, 10 px mono, `--accent` fill, `--on-solid` text; max `99+`.
- Connection item at the bottom: a 6 px dot (success/warning/danger) + provider mark; click opens status.

### 3.2 Context row

- Height 34 px (session) or 30 px (section/filter).
- Padding 0 10 px; radius 6 px; no border.
- Default transparent; hover `--surface-2`; selected `--accent-soft` + 2 px accent left rule.
- Leading 16 px icon/status mark; title 13 px/550; secondary 11 px/`--text-faint`; trailing age/status.
- Actions appear on hover/focus but reserve their width so text does not jump.

### 3.3 Status mark

| State | Mark | Accessible label |
|---|---|---|
| Working | 3 bars sweeping, 14 px | “Working” |
| Needs approval | shield, warning | “Needs approval” |
| Needs answer | question mark, warning | “Needs an answer” |
| Failed | alert, danger | “Failed” |
| Done | check, success | “Done, unreviewed” |
| Reviewed | check, muted | “Reviewed” |
| Idle | 6 px dot, `--text-ghost` | “Idle” |
| Archived | moon, muted | “Archived” |
| Read-only | lock, warning | “Read-only” |

Never rely on colour alone. The row’s accessible name includes the status.

### 3.4 Tabs (session surface)

- Height 36 px; text 12 px/600; inactive `--text-faint`; active `--text`.
- Active indicator: 2 px `--solid` bottom rule, not a filled pill.
- Counts are 10 px mono in parentheses or a small count chip; not a coloured badge.
- Keyboard: `←/→` when the tablist is focused; `Home/End`; `Enter/Space` selects.

### 3.5 Buttons

| Variant | Use | Style |
|---|---|---|
| Primary | One per view | `--solid` fill, `--on-solid` text, 1 px `--solid`; hover `#fff`; active translateY(1px) |
| Secondary | Frequent non-primary | Transparent, 1 px `--border`, `--text`; hover `--surface-2` |
| Ghost | Tertiary, icon buttons | Transparent, no border; hover `--surface-2` |
| Danger | Destructive | `--danger-soft` fill, `--danger` text, 1 px danger-mix |
| Link | Inline navigation | No fill, `--text-dim` underline on hover |

Heights: 28 / 32 / 36; padding 0 10/12/14; radius 6; font 13/550. Focus ring as defined. Disabled opacity .4, cursor not-allowed, tooltip explains why.

### 3.6 Inputs

- Height 32 (compact) or 36 (default); radius 6; 1 px `--border-soft`; `--surface` fill.
- Placeholder `--text-faint`; text `--text`; mono for paths/commands.
- Focus: border `--accent` at 55% + 3 px `--accent-soft` ring; no global outline.
- Error: `--danger` border + a 12 px message below; never only red.
- Textarea: min 1 row, max 8; auto-grow; `resize: none`.
- Search: leading 14 px icon, clear button on the right, `Esc` clears when focused.

### 3.7 Segmented control

- 30 px height; 1 px `--border-soft`; radius 6; buttons 10 px uppercase labels.
- Active: `--surface-3` fill + `--text`; inactive `--text-faint`.
- Used for Detail (Compact/Standard/Full), language, diff mode, inbox filters. Not for primary actions.

### 3.8 Status pill / badge

- 20–22 px height; radius 4 (not pill) for status; 10 px uppercase/mono.
- Working: transparent + sweeping mark + `--text-dim`.
- Needs approval: `--warning-soft` + `--warning` text + shield.
- Failed: `--danger-soft` + `--danger`.
- Done: `--success-soft` + `--success`.
- Counts: 16 px height, 9–10 px mono, `--surface-2` fill; never use a count as a status.

### 3.9 Turn divider

```
TURN 3 · YOU · 14:32
──────────────────────────────────────────────────────────────
```

- 28 px top margin; 10 px uppercase label; 1 px `--border-soft` rule from the left gutter to the right edge.
- No card, no bubble, no avatar.
- The turn number is optional in Compact; keep the user/time label.

### 3.10 Activity row

```
▸ Explored 6 files · ran 3 commands                        1.2s
```

- 30–32 px height; leading 14 px icon; label 13 px/500; summary in `--text-dim`; trailing duration/status in 10 px mono.
- Chevron rotates 90° when open; the row is a button with `aria-expanded`.
- Expanded children are indented 24 px, 28 px rows, hairline-free; use spacing, not boxes.
- Hover: `--surface-2`; focus ring inset.

### 3.11 File change card

```
┌──────────────────────────────────────────────────────────────┐
│ ▸ Changed 4 files                                  +128 −42 │
│   M src/auth/session.ts                              +42 −12 │
│   M src/auth/session.test.ts                         +72 −18 │
│   A src/auth/fixtures.ts                             +14 −0  │
└──────────────────────────────────────────────────────────────┘
```

- 1 px `--border-soft`; radius 8; `--surface`; no shadow.
- Header 34 px: icon, “Changed N files”, stats; click expands.
- Rows 30 px: status letter (M/A/D/R), path (mono 11.5), stats.
- Clicking a row opens the Changes surface at that file.
- `Open diff` action in the header; `Review` in the turn summary.

### 3.12 Shell block

```
$ npm test -- --runInBand                                      exit 0
──────────────────────────────────────────────────────────────
PASS src/auth/session.test.ts
...
```

- Header 30 px: `$` prompt, command in mono 11.5, exit badge right.
- Output collapsed by default; max height 320 px when open; scrolls internally.
- Error exit: coral left rule + exit badge; output opens automatically on failure (respect user preference).
- Actions: copy command, copy output, attach output to prompt, re-run (if safe and allowed).
- Long output: “Show all” or virtualized; never expand a 10k-line output inline by default.

### 3.13 Approval card

- Surface `--surface`; 1 px warning-mix border; radius 8; 12 px padding.
- Header: shield + “Approval needed” + permission kind + risk label + expiry.
- Command/path block: `--surface-inset`, mono 12, max height 160, scroll.
- Meta row: cwd, scope, writes/network, why.
- Actions: primary risk-dependent; scope choices in a menu to avoid a wall of buttons; Deny and Deny & tell agent.
- Focus: the default action; `Y/N` shortcuts; visible shortcut chips.
- After decision: collapses to a 28 px history row with the decision and scope.

### 3.14 Composer dock

- No shadow; 1 px `--border-soft` top; `--bg` background; 16 px padding.
- Container max 760 px, centered; input `--surface`, 1 px border, radius 8.
- Context tray above the input; chips 24 px, 4 px radius, `--surface-2`, 10 px mono type label + 11 px label.
- Bottom bar 32 px: model chip, agent chip, permission chip, add-context, spacer, stop, primary.
- The primary is 32 px; stop is ghost; the send arrow is 14 px.
- Busy state: primary label `Queue`; hint “Enter queues · ⌘↩ sends now”.
- Approval/question state: the card replaces the tray/input region; the input becomes an optional denial/answer field.

### 3.15 Command palette

- Width `min(640px, 100vw - 32px)`; max height 450 px; radius 10; `--shadow-float`; `--surface` with 1 px border.
- Header 44 px: context title (project/session) + `esc`.
- Search 44 px: 16 px icon, 15 px input, mode chip.
- Results: section labels 10 px uppercase; rows 34 px; icon 15 px; label 13 px; description 11 px; shortcut chips right.
- Selected row: `--surface-2` + 2 px accent left rule; no full accent fill.
- Footer 30 px: key hints + brand mark.
- Backdrop: `rgb(0 0 0 / 62%)` with a 2 px blur, no click-through.

### 3.16 Diff

- File header sticky: path mono 12, stats, mode toggle, viewed checkbox.
- Line height 20 px; mono 12; line numbers 11 px `--text-ghost`; context `--text-dim`; additions `--success-soft` background with `--success` text; deletions `--danger-soft` with `--danger` text.
- Hunk header `--surface-2`, 11 px mono, `@@`.
- No full-width green/red blocks; tint the line, not the page.
- Comments: 2 px accent left rule + thread below the line; composer inline.
- Hunk actions appear on hover/focus at the hunk header, not on every line.

### 3.17 Toast

- Bottom-right; max 380 px; `--surface-2`; 1 px border; radius 8; `--shadow-menu`.
- 12 px message; action link; close.
- Success/info auto-dismiss after 4 s; error persists until dismissed.
- Pause the timer on hover/focus; resume on leave. This is a WCAG 2.2 requirement.

### 3.18 Skeleton

- Use the shape of the content: 3–5 rows of 12 px bars at 40–80% width; no shimmering gradients.
- A single subtle opacity pulse at 1.6 s, disabled under reduced motion.
- Keep headers, tabs and composer stable; only the content area skeletonizes.

### 3.19 Empty state

- Left-aligned, max 520 px, 20 px from the top of the content area.
- 10 px uppercase label, 20 px statement, 13 px explanation, one primary action and at most one secondary.
- No illustration unless it is a sanctioned procedural graphic. No centered marketing hero inside the work area.

### 3.20 Tooltip

- 12 px text; `--surface-2`; 1 px border; radius 6; 6 px padding; 200 ms delay; 0 ms close.
- Position above by default; flip if clipped; never cover the trigger.
- Include the shortcut in a `kbd` chip when applicable.

---

## 4. Motion

### 4.1 Curve and durations

```css
--ease-settle: cubic-bezier(.22, 1, .36, 1);
--dur-micro: 120ms;
--dur-control: 160ms;
--dur-panel: 220ms;
```

- Entrances: opacity 0→1 + translateY(4px)→0, 160 ms.
- Exits: opacity 1→0, 120 ms; no scale.
- Menus/palette: opacity + 4 px, 160 ms.
- Panels: opacity + 8 px, 220 ms; no width animation except the rail/context collapse (200 ms).
- New timeline row: fade + 4 px; no height animation that shifts the reading position.
- Approval card: fade + 4 px; no bounce.
- Working mark: 3 bars, 1.2 s loop, 120 ms stagger; stops under reduced motion (static bars with a dot).
- Number changes: no rolling digits; use a 120 ms opacity tick only for live counters.

### 4.2 Rules

- One curve. No spring, bounce, overshoot, blur-in or particle effects.
- Never animate layout on scroll.
- Never animate the stage height.
- Respect `prefers-reduced-motion`: disable all non-essential motion; keep instant state changes and the static working mark.
- No page transitions. Views change instantly; the content may fade 120 ms.
- The only continuous loops are the working mark and the preview loading indicator.

---

## 5. Sound

Sound is optional and **off by default**. When enabled:

- Needs you: a short two-note dry blip (sine, 660→880 Hz, 90 ms).
- Done: a single soft tick (520 Hz, 60 ms).
- Error: a low short tone (220 Hz, 120 ms).
- No sound for every message, hover, or menu.
- Separate volume from any future media; a global mute.
- Reduced motion does not imply sound off; provide separate controls.
- Never autoplay sound on first load.

A coding tool can be used in shared spaces; sound must be a deliberate opt-in.

---

## 6. Copy

### 6.1 Voice

- Calm, specific, technical when needed.
- Sentence case for headings, labels, buttons, empty states.
- Uppercase only for micro-labels and status.
- No exclamation marks, no “Oops”, no “Great job”, no anthropomorphic cheer.
- Name the object and the action. “Couldn’t start the preview: port 5173 is already in use.” not “Something went wrong.”
- Prefer the concrete over the abstract: “4 files changed” not “Changes detected”.

### 6.2 Microcopy patterns

| Context | Pattern | Example |
|---|---|---|
| Empty inbox | Statement + next action | “Nothing needs you. 2 sessions are working.” |
| Empty session | What will happen | “Describe a task. The agent will read, edit, and verify in this workspace.” |
| Approval | What + why + scope | “Run the test suite in acme/api. It writes no files and uses no network.” |
| Deny | Consequence + alternative | “Denied. Tell the agent what to do instead.” |
| Error | What failed + where + next | “Couldn’t open the preview. The dev server exited with code 1. Check the command in Settings.” |
| Queue | Consequence | “Enter queues this message. ⌘↩ sends it now and stops the current run.” |
| Review | Unit + stats | “Review turn 3 · 4 files +128 −42 · tests passed.” |
| Archive | Reversible | “Archived. Restore from the toast or the archive.” |

### 6.3 Forbidden

- “AI-powered”, “magic”, “supercharge”, “unleash”, “seamless”.
- “Just”, “simply”, “easy” for anything that may not be.
- Fake certainty: “Tests passed” when no test command ran.
- Fake zeros: “0 tokens” when the value is unknown.
- Internal IDs in primary copy; keep them behind “Copy ID” or diagnostics.

---

## 7. Accessibility

### 7.1 Targets

- WCAG 2.2 AA.
- Body text contrast ≥ 4.5:1; large text ≥ 3:1; non-text UI ≥ 3:1.
- Focus visible at all times; 2 px ring, 2 px offset.
- Touch targets ≥ 44×44 px on mobile; ≥ 32×32 px on desktop, with 8 px spacing.
- Text resize to 200% without loss of content or function.
- No horizontal page scroll at 320 px width.
- All functionality available by keyboard.
- Motion respects `prefers-reduced-motion`; sound is opt-in.
- Timed content (toasts) can be paused/extended; approval timeout is announced and can be extended? At minimum, show a countdown and a clear expiry.

### 7.2 Semantics

- Rail: `<nav aria-label="Primary">` with links/buttons; current item `aria-current="page"`.
- Context panel: `<nav>` or `<aside>` with a labelled region; rows are buttons or links, not divs with onClick.
- Stage: `<main>`; surface tabs use `role="tablist"`, `role="tab"`, `aria-selected`, `aria-controls`.
- Timeline: `role="log"` with `aria-live="polite"` on a **small status region only**, not the entire timeline. New final messages announce politely; streaming text does not.
- Approvals: `role="alertdialog"` only if focus is trapped; otherwise a labelled region with `role="group"` and an assertive announcement when it appears.
- Status marks: `role="img"` + `aria-label`, or visually hidden text.
- Diffs: table semantics or a labelled pre with line numbers; additions/deletions announced via `aria-label` on lines.
- Palette: combobox pattern with `aria-activedescendant`, listbox, options; focus stays in the input.
- Menus: `role="menu"`, `role="menuitem"`, arrow keys, Home/End, Escape, typeahead.
- Dialogs: focus trap, restore focus, `aria-modal`, labelled title/description.
- Toasts: `role="status"` for info/success, `role="alert"` for errors; pause on hover/focus.

### 7.3 Keyboard and focus

- Focus order follows visual order: rail → context panel → stage header → tabs → content → composer.
- `Ctrl/⌘ B` and `Ctrl/⌘ \` toggle panels without moving focus into a hidden region.
- When a session opens, focus the composer if it is a new session; otherwise keep focus on the tab/row that opened it.
- When a panel closes, restore focus to its trigger.
- `Esc` closes the topmost layer only.
- A skip link (“Skip to work”) is the first focusable element.

### 7.4 Screen reader announcements

- “Approval needed: run npm test in acme/api.” (assertive, once)
- “Turn completed: 4 files changed, tests passed.” (polite)
- “Queued: 2 messages.” (polite)
- “Session archived. Undo available.” (polite)
- Do not announce every streamed token or tool status.

---

## 8. Responsive

| Breakpoint | Shell |
|---|---|
| ≥ 1440 | rail + context + stage + signal |
| 1280–1439 | rail + context + stage; signal collapses to a toggle |
| 1100–1279 | rail + stage; context becomes an overlay drawer; signal toggle |
| 900–1099 | rail + stage; context drawer; signal sheet; stage measure 720 |
| 680–899 | mobile shell: bottom nav, stage full width, details sheet |
| < 680 | mobile shell, single column, 16 px gutters, 44 px targets |

Rules:

- The stage never goes below 360 px without switching to mobile.
- The composer is always reachable; on mobile it is fixed above the safe area.
- Tables become cards or horizontally scroll inside their own container; the page never scrolls horizontally.
- Diff: unified on mobile; split on desktop above 1100 px.
- The rail becomes bottom navigation on mobile; no rail.
- The context panel becomes a full-height drawer with a backdrop; close on route change.

---

## 9. Visual QA checklist

Before shipping a screen:

- [ ] Neutral base ≥ 90%; mustard used only for brand/selection/focus.
- [ ] Exactly one primary action; it is warm-white, not coloured.
- [ ] Every divider is 1 px `--border-soft`; every input border is 1 px `--border`.
- [ ] Radii are from the scale; no 16/20/24 px pills for ordinary controls.
- [ ] At most four type sizes; display only on threshold screens.
- [ ] Micro-labels are 10 px uppercase; essential text is ≥ 12 px.
- [ ] All numbers tabular; metrics right-aligned.
- [ ] No gradients, glass, glow, neon, or coloured shadows.
- [ ] No shadow on panels, cards, composer or timeline.
- [ ] Focus visible on every interactive element.
- [ ] Status has icon + text, not colour alone.
- [ ] Hover-only actions have a focus/touch equivalent.
- [ ] Reduced motion disables entrances/loops.
- [ ] No horizontal page scroll at 320/390/768/1024/1440.
- [ ] Empty, loading, error and offline states exist and are specific.
- [ ] The “remove one decoration” test passes.
- [ ] The 10-second test passes: the primary object and next action are obvious.

---

## 10. What changes from the current styles

| Current | New |
|---|---|
| `--focus` mustard, `#e2bd72`; selected states mix many values | Formalise accent/selection/focus; one token each. |
| Inter/JetBrains Mono referenced but not loaded | Bundle both; fallback stacks; consistent metrics. |
| 26 px uniform timeline gap | Meaning-based 8/14/28 gaps. |
| Composer shadow + blur header | Flat composer, hairline header, no shadow. |
| 9–10 px labels used for instructions | 10 px only for metadata; 12–13 px for actionable copy. |
| Cards with rounded 9/12 px and shadows in project grids | Flat rows/cards with 8 px radius and hairlines. |
| Mixed French/English | One vocabulary per locale; product names excepted. |
| Status as a dot + word in the header | Status system with icon, label, age, and presence in rail/inbox/tab. |
| Arbitrary `color-mix` percentages | Tokenised tints (`--accent-soft`, `--warning-soft`, etc.). |
| `window.confirm` in Git | Shared dialog component; no native confirm. |
| Toast timer ignores hover/focus | Pause/resume; errors persist. |
| No light theme | Dark first; a “paper” theme is a later, separate deliverable. |

---

## 11. Implementation notes

- Put tokens in `ui/src/styles/tokens.css`; import once in `index.tsx`.
- Replace hard-coded hex/px in components with tokens/scale. Add a CI script that greps for `#` colours and `px` outside `tokens.css` (allow a small exception list for one-off illustrations).
- Build primitives before screens: `RailItem`, `ContextRow`, `StatusMark`, `Tab`, `Button`, `IconButton`, `Input`, `SearchField`, `Segmented`, `Badge`, `TurnDivider`, `ActivityRow`, `FileChangeCard`, `ShellBlock`, `ApprovalCard`, `Composer`, `Chip`, `QueueRow`, `Palette`, `Dialog`, `Toast`, `Skeleton`, `EmptyState`.
- Every primitive gets a story/fixture with all states (default, hover, focus, active, disabled, loading, error, dark) and a keyboard test.
- Use CSS `container-type: inline-size` for the stage and panels, not only viewport media queries, so the layout works in split windows.
- Do not add a UI component library. The identity depends on custom primitives; a generic library would flatten it.
- Keep the prototype in `docs/design/prototype` as the visual reference until the production components reach parity.

---

## 12. Acceptance criteria

- [ ] Tokens are the only source of colour, radius, spacing and type values.
- [ ] The app passes the visual QA checklist on Home, Inbox, Session, Changes, Preview, Git and Settings.
- [ ] Keyboard focus is visible and logical on every screen.
- [ ] Screen reader announcements are scoped and not noisy.
- [ ] The layout works at 320, 390, 768, 1024, 1280 and 1440 px.
- [ ] Reduced motion and sound-off are honoured.
- [ ] No screen relies on a font that is not bundled.
- [ ] The prototype and production share the same tokens and measurements.
