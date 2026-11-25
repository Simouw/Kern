# KERN — UI BUILD BRIEF

**Version 1.0 — frontend-only demo shell — English UI**

---

## 0. Your role

You are a senior product designer and frontend engineer. You have shipped interfaces used by millions of people. You care about typography, material, rhythm, focus, and the 40 small decisions that make software feel inevitable.

You are not building a wireframe, a dashboard template, or an "AI demo". You are building the interface of a real desktop-class product, with fake data and simulated behaviour.

Read this entire brief before writing code. Do not summarize it back. Do not ask clarifying questions. Where the brief is silent, decide like a senior designer and move on.

---

## 1. Mission

Build **Kern**, a complete **frontend-only** interface for a local control room that directs coding agents across real projects.

"Frontend-only" means:

- Every screen, surface, overlay, panel, menu and state exists.
- Every control responds: navigation works, state changes, surfaces open, toasts appear.
- There is **no backend, no network request, no real agent, no real Git, no real file system**.
- All data is deterministic mock data, bundled in the app.
- Agent runs, streaming, Git operations, approvals and notifications are **simulated** with timers and local state.
- The result must feel like a shipped product someone uses every day, not a clickable mockup.

The product promise is: **Ask, watch, approve, continue.**

A user opens Kern, resumes the conversation they left, sees what needs their attention, sends a request, watches the agent work, approves what is sensitive, and continues. The chat is home. Attention is a signal. Tools are layers.

**The bar:** a senior design engineer would ship this. A stranger should want to use it after five seconds. If it looks like an AI-generated admin dashboard, you have failed.

---

## 2. Product truth

### 2.1 What Kern is

Kern is a **local, private, keyboard-first control room for coding agents**. It runs on the user's machine, works directly in real project folders, and never sends code or credentials to a Kern cloud.

It is not:

- an IDE with an agent bolted on,
- a chat wrapper around an API,
- a project-management dashboard,
- a marketing page,
- a multi-user collaboration tool.

It is an instrument for **directing and supervising autonomous work**.

### 2.2 Who uses it

1. **The solo builder** — several repositories, several agents in parallel, wants to see what is blocked and resume fast.
2. **The tech lead / reviewer** — approves sensitive actions, understands what changed, prevents an agent from going in the wrong direction.
3. **The design engineer** — uses Studio to see the real rendered project, select an element, and attach an annotation to the chat.
4. **The newcomer** — opens the app for the first time, has no project and no provider configured, must understand the first three steps without a manual.

### 2.3 Vocabulary (use these exact words in the UI)

| Word | Meaning |
|---|---|
| **Space** | A project folder (e.g. Aurora). One chat belongs to one Space. |
| **Chat** | A session / conversation with the agent. |
| **Turn** | One user request plus the agent run it produces. |
| **Run** | The active execution of an agent turn. |
| **Queue** | Messages waiting while a run is active. |
| **Studio** | Floating live preview of the real project, with element selection and annotations. |
| **Recrafter** | Read-only project inventory mode (framework, routes, components, assets). |
| **Workspace** | The code surface: explorer, editor, diff, console, preview. |
| **Full Access** | Global mode that executes sensitive actions without asking. |
| **Attention** | Anything that needs a human: approval, question, failure, finished run to review. |

Never call the agent "AI assistant", "copilot", "chatbot" or "magic". It is **Kern**, or **the agent**.

### 2.4 Principles

1. **Chat is home.** The default screen is a conversation, not a dashboard.
2. **Attention is a signal, not a place.** A dot, a pill, a stack — never a full-screen inbox that replaces the work.
3. **One primary action per context.** Everything else lives in a menu, the rail, or the command palette.
4. **Tools are layers.** Studio floats. Git and Settings take the screen temporarily. Info and model are floating windows. No tool steals a permanent column from the chat.
5. **The material explains hierarchy.** Glass separates floating layers; content sits on solid, readable surfaces.
6. **Motion explains, it does not entertain.** Every animation has a function: entrance, exit, continuity, feedback.
7. **Never lose work.** Tabs, drafts, queue, scroll, window sizes and tour state persist.
8. **Density adapts.** Comfortable by default, compact on demand. Nothing below 11 px.
9. **Local and trustworthy.** Sensitive actions are explicit, scoped, and reversible when possible.
10. **Restraint is the feature.** When in doubt, remove.

---

## 3. Non-negotiables

1. **One self-contained artifact.** Deliver a single `index.html` that opens by double-click, with React 18, ReactDOM and Babel Standalone loaded from pinned CDN URLs, all CSS in one `<style>` block, all icons as inline SVG, all data inline. If your environment supports a multi-file project, use the structure in §17; otherwise the single file is the contract.
2. **No build step, no package install, no API calls.** The app must work with no backend and no external data. Library CDNs for React/Babel and optional Google Fonts are the only allowed requests; if they fail, the app must still run and the system font fallback must look intentional.
3. **No dead UI.** Every button, row, tab, toggle, menu item and shortcut does something visible. If a feature is simulated, it still opens, changes state, or shows a precise toast. A disabled control must look disabled and explain why on hover/focus.
4. **No placeholder content.** No lorem ipsum, no "Item 1", no gray boxes, no "TODO". Every label, path, commit, message, diff, model name and number is realistic and internally consistent.
5. **No external images, logos or icon fonts.** Build abstract project glyphs, model marks and avatars from CSS/SVG. Do not reproduce real trademarks.
6. **No UI library.** Plain CSS with custom properties. Do not use Tailwind, shadcn, Material, Bootstrap, Chakra, Framer Motion, Chart.js, or an icon package. The design must be yours, not a theme.
7. **No fake OS chrome.** The app is the window. Do not draw macOS traffic lights or a browser bar.
8. **No console errors, no React warnings, no broken links, no horizontal page scroll.**
9. **No autoplay sound.** Sound is optional and only after a user gesture.
10. **It must run.** A beautiful screenshot with a broken interaction is a failure.

---

## 4. Art direction

### 4.1 Thesis: **Quiet Instrument**

Kern should feel like the only app on a designer's Mac: quiet enough to leave open all day, precise enough to trust with your code, warm enough to feel human.

Three words: **calm, precise, warm.**

The visual language is a warm graphite instrument, not a blue-black developer tool. Bone-white type. Hairline structure. One ember signal. Editorial serif only where the product speaks to a human. Liquid glass only where a layer genuinely floats.

The emotional target: focused, trusted, slightly warm, expensive. Not excited, not playful, not corporate, not "AI".

### 4.2 References — take mechanics, not skins

| Reference | Take | Do not take |
|---|---|---|
| **Apple** | Material hierarchy, spring physics, restraint, optical typography, one accent, the interface disappearing behind the work. | iOS imitation, oversized rounded cards, fake depth, SF Symbols clones. |
| **Anthropic** | Warm paper/ink sensibility, editorial serif display, generous margins, humane and specific copy. | Beige nostalgia, oversized marketing headlines inside the app. |
| **OpenAI** | Radical neutrality, monochrome discipline, content-first spacing, calm confidence. | Sterile emptiness, generic gray cards. |
| **Linear** | Density, keyboard-first flows, command palette, micro-interactions, crisp hairlines. | Purple gradients, issue-tracker grid, "productivity SaaS" energy. |
| **Raycast / Arc** | Command surface as the nervous system, fast overlays, delightful but restrained motion. | Gimmicks, oversized blur, floating everything. |
| **Braun / Teenage Engineering** | Instrument labels, tactile controls, ruler ticks, functional color. | Skeuomorphism, physical knobs. |
| **GitHub / VS Code** | Functional density for code, diffs, trees, terminals. | Default IDE chrome, blue selection, gray-on-gray. |

### 4.3 Signature details

These five details make the interface recognizably Kern. Use them consistently, never everywhere.

1. **The ember pulse.** A single 6 px ember dot breathes slowly next to an active run. It is the only continuous animation in the app.
2. **The kerned monogram.** A custom `K` made of two strokes with a deliberate gap (the typographic "kern"). Used in the rail, the onboarding, the app icon and the agent label.
3. **Editorial thresholds.** Large Instrument Serif headlines appear only at thresholds: onboarding, empty states, Settings covers, the first chat of a Space. Never in the working chrome.
4. **Ruler ticks.** A row of 1 px ticks, 3 px tall, separates sidebar groups and section headers. Subtle, like a precision instrument scale.
5. **Hairline glass.** Floating layers use a 1 px inner highlight and a soft smoked blur. Content never sits on more than two blurred layers.

### 4.4 Anti-references

Do not produce:

- purple/blue SaaS gradients, mesh gradients, glow blobs;
- glassmorphism on every surface;
- a grid of identical rounded cards;
- a dashboard with KPI tiles;
- neon status colors;
- emoji used as icons;
- oversized marketing hero inside the app;
- "Welcome back, let's get started!" energy;
- fake 3D, isometric illustrations, or AI sparkles;
- a settings page that looks like a different product.

---

## 5. Design system

### 5.1 Color

Two complete themes. **Obsidian** is the default. **Bone** is a true light theme, not an inversion.

#### Obsidian (dark, default)

| Token | Value | Use |
|---|---|---|
| `--canvas` | `#0A0A08` | Behind all layers |
| `--bg` | `#0E0E0B` | Sidebar, rail |
| `--surface` | `#131310` | Content surfaces |
| `--elevated` | `#191916` | Cards, rows, floating surfaces |
| `--hover` | `#201F1B` | Hover |
| `--active` | `#282722` | Selected |
| `--inset` | `#070705` | Code, inputs, wells |
| `--text` | `#F3EFE6` | Primary |
| `--text-2` | `#A9A398` | Secondary |
| `--text-3` | `#746E63` | Tertiary |
| `--text-4` | `#4C473E` | Disabled |
| `--line` | `rgba(243,239,230,0.07)` | Hairline |
| `--line-2` | `rgba(243,239,230,0.12)` | Strong hairline |
| `--line-3` | `rgba(243,239,230,0.20)` | Emphasis |
| `--ember` | `#E4683B` | The one accent |
| `--ember-soft` | `rgba(228,104,59,0.14)` | Tint |
| `--on-ember` | `#140B07` | Text on ember |
| `--work` | `#7FA6C8` | Working |
| `--ok` | `#7FB394` | Success |
| `--danger` | `#D96A5E` | Failure / destructive |
| `--idle` | `#8A857B` | Idle / neutral |

#### Bone (light)

| Token | Value |
|---|---|
| `--canvas` | `#F3EEE4` |
| `--bg` | `#F7F3EA` |
| `--surface` | `#FBF8F1` |
| `--elevated` | `#FFFFFF` |
| `--hover` | `#EFE9DD` |
| `--active` | `#E7E0D2` |
| `--inset` | `#EDE7DB` |
| `--text` | `#181611` |
| `--text-2` | `#5F594E` |
| `--text-3` | `#8B8477` |
| `--text-4` | `#B3AB9C` |
| `--line` | `rgba(24,22,17,0.08)` |
| `--line-2` | `rgba(24,22,17,0.14)` |
| `--line-3` | `rgba(24,22,17,0.22)` |
| `--ember` | `#B8451F` (text-safe) / `#C9502A` (fills) |
| `--work` | `#4F789C` |
| `--ok` | `#4F8A6C` |
| `--danger` | `#B8503F` |
| `--idle` | `#7C7568` |

**Color rules**

- 90% neutrals, 9% bone/ink contrast, 1% ember. Color is functional, never decorative.
- Ember is reserved for: active run, approval border, focus ring, selection, one primary attention marker. Never use it as a large fill, background wash, or gradient.
- State colors appear only in status glyphs, small badges, diff lines, charts and error text. They never color a whole card.
- Diffs: `+` line tint `rgba(127,179,148,0.10)`, `−` line tint `rgba(217,106,94,0.10)`, with a 2 px solid left marker.
- Syntax: keywords ember, strings sage, numbers glacier, comments stone, types bone, punctuation secondary. Keep saturation low.
- Charts: one ember series, one neutral series, hairline grid. No rainbow.
- Contrast: body text ≥ 4.5:1, large text ≥ 3:1, UI borders ≥ 3:1 against adjacent surfaces. Verify both themes.

### 5.2 Typography

Load **Instrument Sans** (UI), **Instrument Serif** (display), **JetBrains Mono** (code) from Google Fonts with `display=swap`, and define a full system fallback. If fonts fail, the app must still look intentional.

| Token | Size / line | Weight | Use |
|---|---|---|---|
| `display-xl` | 52 / 56 | 400 serif | Onboarding, empty workspace |
| `display-l` | 38 / 44 | 400 serif | Threshold headlines |
| `display-m` | 28 / 34 | 400 serif | Settings section covers |
| `title` | 22 / 28 | 600 sans | Surface titles |
| `headline` | 16 / 22 | 600 sans | Chat title, sections |
| `body` | 14 / 22 | 400 sans | Messages, controls |
| `body-strong` | 14 / 22 | 560 sans | Emphasis |
| `callout` | 13 / 19 | 400 sans | Metadata, tool lines |
| `caption` | 12 / 16 | 500 sans | Labels, badges |
| `micro` | 10.5 / 14 | 600 sans, uppercase, `0.08em` | Instrument labels |
| `mono` | 12.5 / 20 | 400 mono | Code, paths, hashes |

**Type rules**

- Serif appears **only** at thresholds and in the brand moment. Never in buttons, tabs, forms or tables.
- Negative tracking: `-0.02em` on display, `-0.01em` on titles. Body tracking `0`.
- Body line length 62–74 characters. Chat column max 720 px.
- Numerals are tabular in Info, Usage, Git, diffs and timers.
- No italics except quoted reasoning and the occasional serif emphasis.
- Uppercase only for micro-labels. Never uppercase a sentence.
- No text below 11 px anywhere, including badges.

### 5.3 Space and geometry

- 4 px base grid, 8 px rhythm. All spacing is a multiple of 4.
- Rail 60 px. Sidebar 288 px (resizable 248–344). Inspector 320 px (optional). Header 52 px. Tabs 36 px. Status bar 26 px.
- Chat column 720 px max, centered; 24 px horizontal padding desktop, 16 px mobile.
- Control heights: 28 (xs), 32 (sm), 36 (md), 44 (touch).
- Row heights: 32 (dense), 40 (default), 48 (comfortable). Density setting switches 36/44.
- Radii: 8, 12, 16, 20, 24, 28, pill. Squircles where it matters: app icon, model marks, composer. Do not round everything to 999.
- Borders are 1 px hairlines. No 2 px outlines except focus.
- Never nest more than two scroll containers.

### 5.4 Material and elevation

Three materials only:

1. **Chrome** — rail and sidebar. Solid `--bg`, 1 px right hairline, no blur.
2. **Floating** — popovers, model picker, notification stack, Studio. Smoked glass: `color-mix(in srgb, var(--surface) 80%, transparent)`, `backdrop-filter: blur(28px) saturate(150%)`, 1 px `--line-2`, inset top highlight.
3. **Sheet** — dialogs, Settings, Git, Spotlight. Solid surface, 1 px border, deep soft shadow.

Shadows:
- `sm`: `0 1px 2px rgba(0,0,0,.24)`
- `md`: `0 10px 30px rgba(0,0,0,.30)`
- `lg`: `0 28px 80px rgba(0,0,0,.45)`

Light theme shadows are 40% weaker. Never animate box-shadow. Never use glass behind more than two lines of text. Never stack more than two blurred layers.

### 5.5 Icons and marks

- Build an `<Icon>` component with a `paths` map of ~40 Lucide-style icons, 1.5 px stroke, round caps, 16/18/20 px. Inline SVG only.
- Status glyphs are custom and animated one-shot: **pencil** (working), **bell** (needs attention), **check** (done), **alert** (failed), **crescent** (idle).
- Model marks: abstract geometric shapes with a 2-tone palette, inside a 6–8 px radius squircle. 20 px in tabs, 28–30 px in lists.
- Project glyphs: a unique abstract mark per Space, monochrome in chrome, tinted when active. Never a letter avatar in a colored circle.
- No emoji. No filled icon sets. No icon fonts.

### 5.6 Motion

| Token | Value |
|---|---|
| `ease-out` | `cubic-bezier(.22,1,.36,1)` |
| `ease-in-out` | `cubic-bezier(.65,0,.35,1)` |
| `press` | 80 ms |
| `hover` | 140 ms |
| `popover` | 200 ms |
| `sheet` | 280 ms |
| `stage` | 220 ms |
| `stagger` | 28 ms, max 5 items |

- Entrances: opacity + 4–8 px translate + `0.98` scale for floating layers. Exit: opacity only, faster.
- Press feedback: `transform: scale(.98)` on buttons and rows, 80 ms.
- Status glyphs animate **once** on state change: pencil 500 ms, bell 640 ms, check 300 ms, alert 400 ms, crescent 500 ms.
- Only the active run's ember dot may loop (3.2 s breathe). Nothing else loops.
- Streaming text: caret 2 × 16 px ember, 1 s blink; content must not jump.
- Respect `prefers-reduced-motion`: durations to 1 ms, transforms to none, keep opacity changes.
- Animate `transform` and `opacity` only. Never width, height, top or box-shadow.
- No page-level fade on first load after onboarding. The app appears instantly.

### 5.7 Sound (optional, P2)

Five synthesized Web Audio cues, ≤ 80 ms, −24 dB: send, receive, approval, error, complete. Use a sine/triangle with a fast decay. Default **off**. Enable only after a user gesture, from onboarding or Settings → Appearance. A "Test cue" button. Never autoplay, never loop.

---

## 6. Shell and navigation

### 6.1 The hybrid model

One shell, three depths. The user never feels they changed apps.

```
┌──────┬────────────────┬───────────────────────────────────────┬─────────────┐
│ Rail │ Sidebar        │ Stage                                 │ Inspector   │
│ 60   │ 288            │ Tabs · Header · Content · Composer     │ 320 (opt.)  │
└──────┴────────────────┴───────────────────────────────────────┴─────────────┘
```

| Depth | What the stage shows | Sidebar shows | Inspector shows |
|---|---|---|---|
| **Conversation** (default) | Chat transcript, composer | Sessions of the active Space | Run details (collapsible) |
| **Workspace** | Explorer + editor/diff/console/preview | File tree, search, source control | Agent run + mini composer |
| **Surface** | Git, Settings or Model catalog, full stage | Surface navigation | Hidden |

Rail items, top to bottom:

1. Kern monogram (home, returns to Conversation).
2. **Chats** (⌘1).
3. **Workspace** (⌘2).
4. **Studio** (⌘⇧D) — opens the floating preview.
5. **Git** (⌘⇧G) — opens the full-screen Git surface.
6. Spacer.
7. **Settings** (⌘,).
8. Connection state: a 6 px dot + "Local" on hover, opens Settings → Connection.

The rail active state is a 2 px ember bar on the left edge plus a bone icon. Inactive icons are `--text-3`; hover lifts to `--text-2` with a 1 px ember-tinted wash.

The **bell lives in the header**, not the rail, so attention is near the work. Header right: bell (with ember dot), inspector toggle, **+** new chat, **⋯** more (Info, Full Access, Shortcuts, Replay tour, Demo actions). No duplicate Studio/Git buttons in the header — the rail owns tools.

### 6.2 Sidebar

- 288 px, solid `--bg`, 1 px right hairline.
- Space selector at top: project glyph, name, path in 11 px mono, chevron. Opens a menu of Spaces, "Add project…", "Manage Spaces…".
- Search field: "Search Kern" + `⌘K`, opens Spotlight.
- Sort segmented control: **Date** / **Project** (icons, 24 px tall, inset track).
- Date mode: active Space only, groups **Pinned**, **Today**, **Yesterday**, **Previous 7 days**, **Older**. Ruler ticks before each group label.
- Project mode: every Space with chats, a project header (glyph, name, chat count), pinned first with a small pin.
- Session row: 30 px model mark, title (13 px, truncate), status glyph, time (11 px). Height 44. Hover: `--hover`, a subtle `⋯` appears. Active: `--active` plus a 2 px ember bar at the left edge of the row.
- Right-click / long-press: Pin, Mark read/unread, Archive, Rename, Duplicate, Export, Delete. Delete opens a confirm with the chat name.
- Footer: 6 px green dot, "Local · connected", "demo" chip. Clicking **demo** opens the Demo menu (Reset data, Replay tour, Scenes, Toggle theme).
- Collapsed state under 1100 px: 72 px, glyphs only, tooltips.

### 6.3 Tabs

- 36 px glass pills, one row, horizontal scroll with fade masks.
- Each tab: 20 px model mark, title (truncate), status glyph, close on hover.
- Active: `--active` fill, bone text, 1 px `--line-2`. Inactive: transparent, `--text-2`.
- Drag to reorder. Pinned tabs stay left and hide the close button.
- `+` opens the project picker / new chat.
- Closing the last tab shows the Space's chat list, not a blank screen.
- Tabs are per Space and persist.

### 6.4 Header

- 52 px. Left: chat title (17/22, editable on double-click), subtitle `Aurora · feat/auth-settings` in 12 px.
- Background transparent at top; becomes glass with a bottom hairline after 8 px of scroll.
- Right: bell, inspector toggle, `+`, `⋯`.
- The notification pill floats below the header, right-aligned, when blockers exist.

### 6.5 Keyboard

| Shortcut | Action |
|---|---|
| `⌘K` | Spotlight |
| `⌘N` | New chat |
| `⌘T` | New tab |
| `⌘W` | Close tab |
| `⌘,` | Settings |
| `⌘1 / ⌘2` | Conversation / Workspace |
| `⌘⇧D` | Studio |
| `⌘⇧G` | Git |
| `⌘⇧I` | Toggle inspector |
| `⌘F` | Find in chat |
| `Enter` | Send |
| `⇧Enter` | New line |
| `Esc` | Close top layer |
| `?` | Shortcuts overlay |

Shortcuts must work globally, except inside text fields where `⌘` shortcuts still apply.

---

## 7. Screens and surfaces

### 7.1 First run: onboarding + tour

The app opens **already populated** with the demo workspace, because an empty shell demos poorly. On first load, show a welcome overlay over the live app; the app is visible but dimmed behind it.

**Step 1 — Welcome.** Centered card 560 px, sheet material. Serif headline: “A quiet place to direct your agents.” Sub: “Kern runs locally, works in your folders, and asks before it touches anything sensitive.” Three compact rows: Connect a provider, Add a project, Start a chat. Primary: **Use the demo workspace**. Secondary: **Connect a provider**. Text: **Skip tour**. A 3-tick progress line.

**Step 2 — Provider (optional).** Device flow card: code `KERN-7F2A`, countdown `04:59`, **Copy code**, **Open console** (toast), **I have a key** (reveals a masked field), **Continue**. All simulate success after 900 ms and advance.

**Step 3 — Project.** A folder picker sheet with three recent folders (Aurora, Northwind, Halcyon), a path field, and **Use the demo workspace** emphasized. Selecting a folder shows a brief scan state (“Reading 412 files…”) then advances.

**Step 4 — First chat.** The composer is focused. Three suggestion chips: “Explain this codebase”, “Fix the failing test”, “Review my last commit”. Clicking fills the composer, does not send. Primary: **Start chatting**.

**Guided tour (6 stops).** Coach marks with a spotlight cutout (4 px ember ring, backdrop `rgba(0,0,0,.55)`, no blur over the target). Tooltip 300 px, floating material, arrow. Each: step count `1 / 6`, title, one sentence, **Back / Next / Skip**. Stops:

1. **Spaces** — “Each Space is a folder. Chats, tabs and Studio stay with it.”
2. **Attention** — “The glyph tells you what needs you: pencil working, bell approval, check done, alert failed.”
3. **Composer** — “Describe the work. Attach files, switch models, or queue a follow-up.”
4. **Studio** — “Open a live preview, select an element, attach a note to the chat.”
5. **Git** — “Review every change before it becomes a commit.”
6. **Workspace** — “When you need the code, the same session becomes an editor.”

Persist `tourCompleted`. Replay from Settings → About and the command palette. `Esc` skips. The tour must not block keyboard navigation beyond focus trapping inside the tooltip.

### 7.2 Chat

The hero screen. It must be perfect.

**Layout.** 720 px column, centered, 24 px padding. Header 52. Tabs 36. Composer floats at the bottom with a 24 px inset and a soft fade above it. No permanent right rail below 1440 px.

**User message.** Right-aligned bubble, max 560 px, 16 px 18 px padding, radius 18 with the bottom-right corner at 6 px, glass-tinted surface, 1 px `--line`. Time on hover (11 px). Context menu: Copy, Edit, Retry, Branch.

**Agent message.** Flat, no bubble, full column width. A 16 px model mark + `Kern` micro-label + time. Markdown 14/22. The mark appears once at the start of a response, not on every paragraph.

**Markdown.** H2 16/24 600, H3 14/22 600, lists with 6 px gaps, blockquote with a 2 px ember-tinted left rule, inline code in `--inset` with 4 px radius, tables with hairlines, links ember with underline on hover. No headings larger than 18 px inside chat.

**Code block.** Header row: language micro-label + copy button, 1 px bottom hairline. Body: `--inset`, mono 12.5/20, 12 px padding, horizontal scroll. Simple syntax highlighting via token spans. No line numbers by default. Copy shows "Copied" for 1.2 s.

**Tool summary line.** 36 px, full width, 1 px top hairline, chevron + icon + label + meta + duration. Examples:
- `Explored 6 files · 3 searches` — 12s
- `Edited 4 files · +128 −42` — 4s
- `Ran 3 commands · 2 passed, 1 failed` — 18s

Click expands inline: 28 px rows with file/command, status glyph, duration; each row can reveal a compact output block. No cards, no ledger, no grouped turns.

**Thinking.** A quiet button `Thinking · 4s` with a small waveform icon. Opens an inline disclosure, 13/20, `--text-2`, max-height 240 with scroll. Hidden by default.

**Changes.** A full-width row under the response: diff icon, `Changes`, `5 files`, `+128 −42`, chevron. Hover: `--hover`. Click: opens Git on Changes.

**Approval card.** Inline, radius 16, 1 px `rgba(228,104,59,.28)`, background `--elevated`. Header: `Shell · execute` + `Risk · medium` (caption, ember). Body: command in inset mono, cwd in 12 px with a folder icon. Actions: **Allow once** (primary bone), **Deny**, **Deny with note…**, `Full Access →` as a text link. Deny with note expands an inline field + **Send denial**. After decision, the card collapses to a resolved row: `Allowed · just now` or `Denied · with note` and keeps the command visible. No JSON, no giant diff.

**Question card.** When the agent needs a decision: 1 px `--line-2`, headline question, two option buttons (A/B) with a one-line consequence each, plus a free-text field and **Reply**. Used in the Halcyon pricing chat.

**Error.** Inline row with danger icon, message, and **Retry**. Never a full-screen error.

**Streaming.** Intent line, then tool lines appear sequentially, then text streams ~20 ms/word. Reserve space to avoid layout shift. Auto-follow only if the user is within 80 px of the bottom; otherwise show a `New messages ↓` pill.

**Seeded transcript.** On load, the active chat already contains the full conversation described in §8.4, with a pending approval. Do not auto-run the simulation on load.

**Empty chat.** Composer centered at 38% height, serif line “What should we build?”, three suggestion chips, no other chrome.

**Scroll.** Preserve per chat. No scroll anchoring jank. The composer never covers the last message.

### 7.3 Composer

Floating glass bar, 720 px max, 22 px radius, 10 px padding, 1 px `--line-2`, inset top highlight. Above it, optional chips: queue, Studio attachments, Recrafter.

- Textarea: 14/22, placeholder “Ask Kern to build, fix, review…”, auto-grow 1–6 lines, then scroll. No focus outline on the bar except a 1 px ember ring at 40%.
- Bottom row: model selector (20 px mark + name + chevron), `+` menu, spacer, hint `⏎ send · ⇧⏎ newline` (11 px, hidden when busy), send button. Send is a 32 px bone circle with an ink arrow; disabled at 40% when empty.
- Busy: send becomes a stop square; label `Stop`; queue count chip `2 queued` next to it.
- `+` menu (floating, 280 px): Attach file, Attach image, Agent, **Recrafter** toggle, Studio selection, Permissions. Each has an icon and a one-line description. Attach file/image opens a fake picker (three files) and adds a chip. **Agent** opens a small picker: Build (default, edits and runs), Plan (read-only, produces a plan), Review (no edits, findings only). Selecting one adds a 24 px chip in the composer and a badge in Info.
- Recrafter active: chip `Recrafter · project inventory` with an × above the composer; placeholder becomes “Inventory this project…”.
- Attachments: 28 px chips with filename, type icon, ×; max 3 visible + `+N`.
- Queue: 28 px chips, max 3 + `+N`. Click opens a menu: Edit, Send now, Move up, Move down, Steer, Delete. Sending while busy adds to the queue.
- Drafts persist per chat. Read-only imported chats disable the textarea and show **Adopt session**.
- `Enter` sends; `Shift+Enter` newline; `⌘Enter` sends without closing.

### 7.4 Notifications

- **Header bell:** 18 px icon, 7 px ember dot when blockers exist. No number.
- **Pill:** floats below the header, right: 34 px glass pill, bell + `3` in a 18 px ember circle + `Needs you`. Click opens the stack.
- **Stack:** 360 px, top-right, max 3 cards + `+2`, 28 ms stagger, drop-in spring. Card: state icon, title, one-line detail, Space, age, actions. Bloquants only by default.
  - Approval: **Allow** / **Deny** / **Open**.
  - Question: **Open**.
  - Failure: **Retry** / **Open**.
  - Done: **Open**.
- **Panel:** `View all` opens a 420 px right sheet with filters `Needs you 3`, `Working 2`, `To review 4`, `All 9`. Rows 56 px, grouped by state, with Space and age. Empty state: “Nothing needs you.” + serif line.
- Acting on a card resolves it, decrements the counters, shows a toast, and closes the stack.
- Simulate an OS notification as an in-app toast in the bottom-right, never a real browser permission prompt.

### 7.5 Spotlight (⌘K)

Centered 640 px floating sheet, radius 24, backdrop `rgba(0,0,0,.45)` with 6 px blur. Input 18 px, placeholder “Search chats, files, commands…”. Sections: **Chats**, **Messages**, **Files**, **Commands**, **Actions**. Rows 44 px: icon, title, excerpt/path, Space, shortcut. Keyboard: ↑↓, Enter, Esc. Footer: `↑↓ navigate · ⏎ open · esc close`.

Seed results for `auth`: “Refine the auth flow”, a message excerpt, `src/components/auth/DeviceFlow.tsx`, command “Open Git”, action “Toggle theme”. Empty query: recent chats + six actions (New chat, Open Workspace, Open Studio, Open Git, Settings, Replay tour). No results: “Nothing matches “x”.” + **Search all Spaces** (simulated).

### 7.6 Model picker and catalog

**Picker:** 480 × 600 floating window, centered over the chat. Search at top. Sections: **Favorites**, **Recent**, **More models**. Row 52 px: 32 px model mark, name, provider, `200K` context, price `$3 / $15` per Mtok, check on selected, `Connected` dot. Footer sticky: **Browse all models & providers · 34 providers, 412 models**.

**Catalog:** full stage, header with search and provider filter. Left list of providers with counts, connected check. Main list grouped by provider. Selecting a model updates the composer and closes the catalog with a toast. Empty provider state: “No models from this provider.” + **Add provider**.

Use plausible names and abstract marks: Claude Sonnet 4.5 (Anthropic), GPT-5.1 (OpenAI), Gemini 3 Pro (Google), DeepSeek V4.1, Grok 4.1, Kimi K2, Mistral Large 3, Llama 4.2, Qwen 3.5 Max. Do not use real logos.

### 7.7 Studio

Floating window, default 680 × 480, draggable by the header, resizable from the corner, size and position persisted per Space. Glass material, radius 20, deep shadow.

Header: `Studio`, `Aurora`, `● Live` (sage dot), **Select** toggle, refresh, expand, close. A small **Advanced** popover holds the dev command (`bun run dev`), port `5173` and an upstream field. Below: URL `localhost:5173` in mono 11 px, device segmented control (Desktop / Tablet / Mobile).

Preview: a **real rendered mini app**, not an image. Build a light “Aurora Pay — Settings” page inside a 1 px frame: app bar, profile card, notification toggles, a billing row, a danger zone. It must look like a different, polished product, scaled to fit. This contrast between dark shell and light preview is a signature moment.

- `Select` mode: cursor crosshair, hover draws a 1 px ember outline + a 10 px label with the selector (`section.auth-card > button.primary`). Click opens a popover near the element: selector mono, note field, **Attach to chat**, **Cancel**. Attaching adds a chip to the composer and shows a toast.
- Bottom bar: `0 attached` / `2 attached`, hint. Error state: card with `HTTP 500 · Preview failed`, message, **Retry**.
- **Recrafter** tab: read-only inventory. Framework `Vite + React 19`, 42 routes, 18 components, 12 assets, 3 environment keys. A tree/list, no execution. A note “Read-only inventory”.
- Close preserves state; reopening restores. Switching Space switches Studio context.

### 7.8 Git

Full stage. Header 56: repo name `aurora`, branch `feat/auth-settings`, upstream, `↑3 ↓0`, **Fetch**, **Pull**, **Push**, refresh, close. Left nav 220: Changes, History, Branches, Pull requests, Issues, Releases. Content on solid surface.

**Changes:** two columns, 42% / 58%. Left: commit box (textarea, `AI message` link, **Commit**, **Commit & push**, staged/unstaged counts), then Staged and Changes lists (28 px rows, file icon, path, `+N −N`, hover stage/unstage). Right: diff header (path, `modified`, **Discard**), unified diff with line numbers, syntax highlight, add/remove tints, hunk headers. Discard requires a second click: the button becomes `Confirm discard` for 3 s. Empty state: “Working tree clean.” + serif line.

**History:** commit list with graph lanes (SVG), hash, message, author, relative time, refs. Selecting a commit shows its diff on the right.

**Branches:** current branch card, local/remote lists, checkout/create/merge/rebase/delete. Delete is destructive with confirmation. One branch shows a conflict banner example (abort/continue).

**Pull requests:** PR #482 “Refine the auth flow”, author, `feat/auth-settings → main`, checks (3 passed, 1 running), reviewers, **Open on GitHub** (toast), merge box disabled with reason “Checks are still running”.

**Issues:** 3 rows with labels, numbers, assignees, open/closed filter.

**Releases:** v1.4.0 draft with notes and assets, **Publish** (confirm).

**Empty repo:** centered serif “This folder isn’t a Git repository.” + **Initialize repository** (simulated, shows a 1.2 s progress then the Changes view).

### 7.9 Settings

Full stage, 232 px left nav, content max 760 px. Serif section cover at the top of each section, 28 px, with a one-line description. Controls 36 px, grouped in cards with hairlines, 24 px gaps.

Sections and controls:

1. **General** — launch behaviour (Last chat / Home), language (English), local token (masked, Copy, Reveal), updates (Check now), diagnostics.
2. **Spaces** — 3 project rows (glyph, name, path, chats, default model), Add project, Edit (name, color, icon, instructions, default model), Remove (confirm).
3. **Appearance** — Theme (Obsidian / Bone / System), Density (Comfortable / Compact), Text size (S / M / L), Glass (Full / Medium / Off), Motion (Full / Reduced / Off), Sounds (toggle + Test cue), Accent (Ember, fixed with a note).
4. **Providers** — provider cards with status, masked key, **Test connection** (900 ms spinner then success), **Refresh catalog**, **Add custom provider** (base URL, protocol, models). Below, an **MCP servers** card: `filesystem` connected · 12 tools, `playwright` connected · 8 tools, **Add server** (name, command, args).
5. **Connection** — OpenCode Console device flow, `KERN-7F2A`, countdown, org `simolorotor`, **Sign out** (confirm), API key fallback.
6. **Usage** — rolling 24 h 42%, weekly 68%, monthly 31%; SVG bar chart of 7 days; budget $20, used $6.42; warning at 80%; meters table with tabular numerals.
7. **Permissions** — Full Access toggle (opens a real confirmation dialog: what it disables, scope, **Enable Full Access**), rules list (allow/deny patterns, add rule), workspace confinement, protected files `.env`, keys.
8. **Shortcuts** — two-column key map with `kbd` pills.
9. **Notifications** — OS notifications, sounds, badge, Do Not Disturb with time range.
10. **About** — Kern 0.2.0, engine Rust, commit `301bba7`, licenses, **Replay tour**, **Reset demo data**, **Scenes** (Chat, Workspace, Git, Settings, Onboarding, Empty, Error).

Every toggle/select applies instantly. Theme, density, glass and motion changes must visibly affect the app live and persist via `localStorage` (guarded in try/catch).

### 7.10 Workspace

The hybrid depth. Same session, code surface.

Layout: sidebar becomes Explorer (file tree, search, source control summary). Stage: session tabs (36) + editor tabs (34) + editor. Inspector: Agent dock (320, collapsible). Status bar 26 at the bottom.

**Explorer:** tree of the Aurora repo: `src/components/auth/`, `src/styles/`, `docs/`, `package.json`, `vite.config.ts`. File icons by type, git status letters (M, A, U), folder chevrons, hover actions (new file, refresh, collapse). Search field filters files. Source control section shows `1 staged · 4 changes`.

**Editor tabs:** `Settings.tsx`, `DeviceFlow.tsx`, `settings.css`. Close buttons, dirty dot, overflow scroll.

**Editor header:** breadcrumbs `src / components / Settings.tsx`, mode segmented control **Code · Diff · Console · Preview**, split toggle, more. A subtle overview ruler on the right with change markers.

**Code:** read-only, line numbers, syntax highlight, current-line tint, 13/21 mono, 64 px max width? No — full width. Selection color ember at 18%. Gutter with diff markers. No minimap. Clicking a line sets the cursor position in the status bar.

**Diff:** unified/split toggle, file selector, +/− tints, hunk headers, `+128 −42` summary.

**Console:** fake terminal, prompt `aurora ❯`, seeded output from `bun run dev` and `bun test` with one failure. Input accepts canned commands: `help`, `ls`, `git status`, `bun test`, `clear`. Unknown commands print “demo: command not available”. No real execution.

**Preview:** the same light Aurora Settings page as Studio, in a device frame, with a reload button and a URL bar. Responsive device widths.

**Agent dock:** header `Run · Working` + ember pulse; a compact vertical timeline of the current run (intent, tool steps, approval), a mini composer, **Open chat** button. When the run is done, it shows `Done · 3 files changed` and **Review changes**.

**Status bar:** branch (opens Git), sync `↑3 ↓0`, errors 0 / warnings 2, `TypeScript React`, `Ln 42, Col 8`, `Spaces: 2`, `UTF-8`, model mark + `Claude Sonnet 4.5` (opens picker). Height 26, 11 px, `--text-3`, hover bone.

### 7.11 Floating windows, menus and dialogs

- **Info:** 360 × 420 floating. Session title, model, agent, tokens in/out, cost, context meter (68% of 200K), duration, queue count, permissions mode, session ID (copy), folder (copy). Draggable, remembered.
- **Notifications panel:** 420 px right sheet.
- **Project picker:** 520 px sheet, recent folders, path field, **Use demo workspace**.
- **Full Access dialog:** 440 px, serif title “Turn off the questions?”, bullet consequences, scope, **Enable Full Access** in ember text (not a filled red button), **Cancel**.
- **Context menus:** 220–260 px, floating material, 32 px rows, keyboard navigable, separators as hairlines, danger items in danger color.
- **Toasts:** bottom-right, 360 px, glass, 4 s, one action max, stack max 3. No progress bars.
- **Tooltips:** 400 ms delay, 11 px, dark solid, 6 px radius, max 2 lines.

### 7.12 Mobile (< 820 px)

- Bottom tab bar 56 + safe area: **Chats**, **Workspace**, **Inbox**, **Settings**. Active tab ember icon + label; Inbox carries a 15 px ember count.
- Chat full screen: compact header 48 with back, title, bell; tabs horizontal scroll; composer sticky with 12 px inset; 16 px padding.
- Chats list: Space selector, search, sort, session rows. No sidebar.
- Inbox: full-screen notification list with the same filters.
- Spaces: project list, add project.
- Settings: simplified list that opens full sections as sheets.
- Workspace: explorer and editor stack; mode segmented control; agent dock becomes a sheet.
- Studio and Git show a precise toast: “Studio is available on desktop.” Do not fake a broken layout.
- Model picker and Info become bottom sheets (max 88vh).
- Touch targets 44 px. No hover-only affordances. No horizontal scroll at 320 px.

### 7.13 States

Design every one; they are part of the product.

| State | Treatment |
|---|---|
| No project | Empty chat + project picker + serif “Start with a folder.” |
| No provider | Inline banner above the composer: “Connect a provider to start.” + **Open connection** |
| No chat | Sidebar empty state with **New chat** |
| Empty chat | Centered composer, serif line, 3 suggestions |
| Imported session | Composer disabled, banner “Imported from OpenCode · read-only” + **Adopt session** |
| Git absent | Serif empty state + **Initialize repository** |
| Preview failed | Studio error card + **Retry** |
| Server offline | Inline banner “Local server unreachable. Retrying…” + pulsing dot |
| Provider error | Inline error row + **Retry** |
| No search results | “Nothing matches “x”.” + suggestion |
| Loading | Skeleton rows with a 1.2 s shimmer, never a full-screen spinner |
| Long content | Truncate with ellipsis + tooltip; paths wrap at `/` |
| 99+ notifications | `99+` pill, no layout shift |
| Destructive | Confirm or undo toast, never both |

---

## 8. Demo data

Everything below must appear, exactly, coherently. Times are relative to **Wednesday 25 November 2026**.

### 8.1 Spaces

| Space | Path | Stack | Glyph | Tint |
|---|---|---|---|---|
| **Aurora** | `~/code/aurora` | TypeScript · React · Vite | concentric arc | `#7A9CC6` |
| **Northwind** | `~/code/northwind` | Rust · Axum · SQLite | chevron | `#74B3A8` |
| **Halcyon** | `~/code/halcyon` | Next.js · MDX | two bars | `#C6A472` |

### 8.2 Chats

| Chat | Space | Model | State | Time | Meta |
|---|---|---|---|---|---|
| Refine the auth flow | Aurora | Claude Sonnet 4.5 | needs approval | 12:41 | pinned · 5 files +128 −42 |
| Ship the settings redesign | Aurora | GPT-5.1 | done | Yesterday | pinned |
| Fix the flaky test | Aurora | Gemini 3 Pro | working | 11:18 | |
| Review the API contract | Aurora | Claude Sonnet 4.5 | done | Yesterday | |
| Polish the empty states | Aurora | DeepSeek V4.1 | idle | Mon | |
| Add rate limiting to the gateway | Northwind | Claude Sonnet 4.5 | failed | 10:02 | |
| Migrate billing to Postgres 17 | Northwind | GPT-5.1 | working | 09:40 | |
| Audit the MCP client | Northwind | Gemini 3 Pro | done | Yesterday | |
| Rewrite the pricing page | Halcyon | GPT-5.1 | needs answer | 12:05 | |
| Set up analytics | Halcyon | Gemini 3 Pro | idle | Fri | |

Open tabs at start: Refine the auth flow, Fix the flaky test, Review the API contract.

### 8.3 Models

Favorites: Claude Sonnet 4.5 (Anthropic, 200K, $3/$15), GPT-5.1 (OpenAI, 400K, $2.50/$10), Gemini 3 Pro (Google, 1M, $1.25/$10).
Recent: DeepSeek V4.1, Grok 4.1.
More: Kimi K2, Mistral Large 3, Llama 4.2, Qwen 3.5 Max.
Providers: Anthropic 12, OpenAI 18, Google 9, DeepSeek 4, OpenRouter 236, OpenCode Zen 8.

### 8.4 The active transcript — “Refine the auth flow”

**User:** “The settings screen is getting crowded. Can you simplify the auth section and keep the device flow?”

**Kern:** “I’ll inspect the settings shell and the auth components, then split the section without changing the device flow.”

**Tool:** `Explored 6 files · 3 searches` — 12s.
Expanded: `src/components/Settings.tsx`, `src/components/auth/DeviceFlow.tsx`, `src/components/auth/SessionToken.tsx`, `src/styles/settings.css`, `docs/auth.md`, `src/api/auth.ts`; searches: `device flow`, `session token`, `auth section`.

**Kern:** “The auth section mixes three concerns: provider keys, the Console device flow, and the session token. I’ll group providers and the device flow, then move the token behind Advanced.”

**Code block (tsx):**
```tsx
export function AuthSettings() {
  return (
    <Section title="Authentication">
      <ProviderKeys />
      <DeviceFlow />
      <Advanced>
        <SessionToken />
      </Advanced>
    </Section>
  );
}
```

**Tool:** `Edited 4 files · +128 −42` — 4s.
**Tool:** `Ran 3 commands · 2 passed, 1 failed` — 18s.
Expanded:
- `bun run typecheck` — passed — 2.1s
- `bun run test:auth` — failed — 6.4s
- `bun run lint` — passed — 1.2s

**Error block:**
```
FAIL src/auth/device-flow.test.ts
  ● refreshes token after rotation
    expected 401 to be 200
```

**Kern:** “The failure is in the test fixture, not the flow: the mocked clock doesn’t advance past the refresh window. I can update the fixture, or leave it and open the test for you.”

**Approval:** `Shell · execute` — Risk medium — `bun run test:auth -- --update` — in `~/code/aurora`.

**Queue:** “Also update the README” and “Run the e2e tests”.

**Thinking:** `Thinking · 4s` — “The token refresh path reads `expiresAt` from the session, so the fixture needs a fake timer advance before rotation. Updating the fixture is safe; it doesn’t touch runtime code.”

### 8.5 Other chats (must open with distinct content)

- **Fix the flaky test** — working: intent, a running tool line `Running 3 commands…` with a spinner, a note “Reproducing the failure 5 times”. No approval.
- **Ship the settings redesign** — done: summary “Split auth, moved tokens to Advanced, added the new density switch.”, changes `7 files +214 −96`, tool lines, a “Reviewed by you” mark, **Open Git**.
- **Review the API contract** — done: a markdown table of 4 endpoints, risks, and “No breaking changes found.” plus a changes row.
- **Add rate limiting to the gateway** — failed: error `connection refused: 127.0.0.1:5432`, **Retry**, last successful step above.
- **Rewrite the pricing page** — needs answer: question card “Should the annual toggle default to annual or monthly?” Options: “Annual by default — +18% conversion in the last test” / “Monthly by default — lower commitment”. Free-text + Reply.
- **Audit the MCP client** — done: a compact findings table (3 rows), “2 issues, 1 suggestion”, changes row.

### 8.6 Git data (Aurora)

- Branch `feat/auth-settings`, upstream `origin/feat/auth-settings`, ahead 3, behind 0.
- Staged 1: `src/components/auth/DeviceFlow.tsx` +8 −2.
- Changes 4: `src/components/Settings.tsx` +46 −0; `src/styles/settings.css` +28 −22; `docs/auth.md` +12 −12; `src/api/auth.ts` +34 −6.
- Untracked 1: `src/components/auth/SessionToken.tsx`.
- History: `refactor(auth): split device flow from session token` (you, 2h), `fix(ui): restore density switch` (you, 5h), `test(auth): cover token rotation` (Maya Chen, yesterday), `chore: bump vite to 6.1` (you, yesterday), `feat(settings): add appearance section` (Maya Chen, Mon), `docs: rewrite auth guide` (you, Mon), `fix: contrast on ghost buttons` (Léa Martin, Fri), `init: aurora console` (you, Oct 12).
- Branches: `main`, `feat/auth-settings` (current), `fix/flaky-test`, `release/1.4`, `chore/deps`.
- PR #482 “Refine the auth flow”, `feat/auth-settings → main`, checks 3 passed 1 running, reviewers Maya Chen and Léa Martin.
- Issues: #471 “Density switch resets on reload” (bug), #468 “Add passkey support” (enhancement), #455 “Document device flow” (docs).
- Release: v1.4.0 draft, 12 commits, 3 contributors.

### 8.7 Notifications

1. Approval needed · Aurora · 2m · `bun run test:auth -- --update` · Allow / Deny / Open.
2. Kern has a question · Halcyon · 18m · annual toggle default · Open.
3. Run failed · Northwind · 41m · `connection refused: 127.0.0.1:5432` · Retry / Open.
4. Run finished · Aurora · 1h · Settings redesign · Open.
5. Run finished · Northwind · 2h · MCP audit · Open.

Counters: Needs you 3, Working 2, To review 4, All 9.

### 8.8 Info and usage

Active session: model Claude Sonnet 4.5, agent Build, tokens 18,420 in / 5,912 out, cost $0.42, context 68% of 200K, duration 4m 12s, queue 2, permissions “Ask”, session `ses_7f2a91c4`, folder `~/code/aurora`.

Usage: rolling 42%, weekly 68%, monthly 31%, budget $20, used $6.42, warning at 80%. Seven-day bars: 1.2, 3.4, 2.1, 5.8, 4.2, 6.1, 3.9.

### 8.9 Content rules for demo data

- Real repository names and file paths, plausible diffs, real code syntax.
- Times consistent across sidebar, Git and notifications.
- Costs computed from tokens at the model’s price; keep one decimal.
- No two chats with the same title. No "Untitled".
- Names: You, Maya Chen, Léa Martin, Tomás Rivera.
- Hashes are 7 hex chars. Branch names are lowercase with slashes.
- Everything is fictional; never imply a real person or company.

---

## 9. Simulation

### 9.1 State model

A single in-memory `demo` store (React context or `useReducer`) with:

```
spaces, chats, tabs, activeSpace, activeChat,
messagesByChat, runsByChat, queueByChat,
notifications, settings, ui (theme, density, glass, motion, inspector),
studio (open, spaceId, size, position, selectMode, attachments),
git (tab, selectedFile, staged, committed), tour (step, completed)
```

Persist to `localStorage` under `kern.demo.v1` with try/catch and a memory fallback. **Reset demo data** clears it and reloads the seeded state.

### 9.2 Sending a message

When the user sends in the active chat:

1. 0 ms: append the user bubble; clear the composer; set the chat state to `working`; sidebar row updates; rail/bell unchanged.
2. 120 ms: show the agent intent line; the send button becomes Stop; the ember pulse starts.
3. 1,500 ms: add tool line `Exploring files…` with a spinner.
4. 3,300 ms: resolve it to `Explored 6 files · 3 searches · 12s`; expandable.
5. 3,800 ms: stream the response text at ~20 ms/word.
6. 5,200 ms: add `Editing 2 files…`; resolve at 6,400 ms to `Edited 2 files · +42 −8 · 4s`.
7. 6,800 ms: add a code block.
8. 7,600 ms: add `Running 3 commands…`; resolve at 9,000 ms to `Ran 3 commands · 2 passed, 1 failed · 18s`.
9. 9,400 ms: show the error block.
10. 9,800 ms: show the approval card; set state to `needs_approval`; increment the bell; add a notification; emit a toast “Approval needed · Aurora”.
11. Wait for the user. **Allow once** → 400 ms spinner → 2,200 ms success → changes card `3 files +42 −8` → state `done` → toast “Run finished”.
12. **Deny** / **Deny with note** → resolved row; state `idle`; no changes.
13. **Stop** at any point → clear timers, mark the last step `Stopped by you`, state `idle`, toast “Run stopped”.
14. If the user sends while `working`: add to the queue instead of starting; show the chip; toast “Added to queue”. Clicking a chip offers Send now (starts after the current run) or Delete.

All timers must be cancellable on chat switch, unmount or Stop. No timer may update another chat. Streaming must not remount the list.

### 9.3 Other simulations

- **Git stage/commit:** toggling a file moves it between lists; commit requires a message; committing prepends a history row, clears the box, shows a toast, and updates ahead by 1. AI message writes a realistic message after 900 ms.
- **Studio attach:** adds a chip, updates the attached count, toast “Attached to chat”.
- **Settings:** every control mutates state immediately; theme/density/glass/motion apply via `data-*` attributes on `<html>`.
- **Onboarding:** selecting the demo workspace completes steps; the tour advances; replay resets it.
- **Notifications:** actions resolve cards and update counters; filters switch lists.
- **Search:** fuzzy filter over the seeded index, 120 ms debounce, keyboard selection.
- **Workspace console:** canned outputs only; `clear` empties; no eval.
- **Mobile:** every tab navigates.

No `setInterval` loops except the ember pulse and the streaming caret. No `Math.random` in layout or data; if you need jitter, seed it.

---

## 10. Copy

Voice: calm, specific, literate, never cute.

- Sentence case for everything except micro-labels.
- Verbs first on buttons: **Allow once**, **Open Git**, **Attach to chat**, **Replay tour**.
- No exclamation marks. No “Oops”. No “Let’s”. No “magic”. No “unleash”. No “supercharge”.
- Errors say what happened and what to do next. “Preview failed with HTTP 500. Retry, or open the project in a tab.”
- Empty states: one serif line + one sentence + one action.
- Status: “Working”, “Needs you”, “Done”, “Failed”, “Idle”. Never “Thinking…” as a permanent label.
- Hints are short: “⏎ send · ⇧⏎ newline”.
- Timestamps: `12:41`, `Yesterday`, `Mon`, `2m ago`.
- Use curly quotes and en dashes in prose. Use straight quotes in code.

Examples:

| Bad | Good |
|---|---|
| Welcome back! Let’s get started 🚀 | Pick up where you left off. |
| Your AI assistant is thinking… | Exploring 6 files · 3 searches |
| Oops! Something went wrong. | The run failed: connection refused. Retry. |
| Unlock the power of agents | Direct your agents. |
| No data available | Nothing needs you. |

---

## 11. Accessibility

Non-negotiable.

- Semantic landmarks: `nav`, `main`, `aside`, `header`, `footer`. Buttons are `<button>`; links are `<a>`.
- Visible focus: 2 px ember ring, 2 px offset, on every interactive element. Never `outline: none` without a replacement.
- Dialogs: `role="dialog"`, `aria-modal`, labelled by the title, focus trapped, `Esc` closes, focus returns to the trigger.
- Menus: `aria-haspopup`, `aria-expanded`, arrow keys, `Home/End`, `Esc`.
- Tabs: roving tabindex, arrow keys, `aria-selected`.
- Icon-only buttons: `aria-label` + tooltip.
- Status is never color-only: glyph + text + `aria-label` (“Working”, “Needs approval”).
- Live regions: run status in `aria-live="polite"`; toasts in a polite region; no duplicate announcements on every streamed word.
- Streaming text must not steal focus or scroll.
- Contrast AA in both themes; verify `--text-3` on `--surface` and ember on bone.
- Touch targets ≥ 44 px on mobile.
- `prefers-reduced-motion` disables transforms and looping.
- Zoom to 200% must not clip or overlap.
- Full keyboard path: open app → switch Space → open chat → send → approve → open Git → commit → back. No traps.

---

## 12. Responsive rules

| Width | Behaviour |
|---|---|
| ≥ 1440 | Rail + sidebar + stage + inspector (open by default in Conversation). Chat 720. |
| 1100–1439 | Inspector collapsed by default; sidebar 288. |
| 820–1099 | Sidebar collapses to 72 px glyph rail on demand; inspector as overlay. |
| < 820 | Mobile shell: bottom tabs, no rail/sidebar, full-screen chat, sheets. |
| < 420 | Single column; composer full width; tabs scroll; no horizontal overflow. |

Test at 1440×900, 1280×800, 1024×768, 820×1180, 390×844 and 320×568. The first viewport at 1440 must show: sidebar, tabs, chat with a pending approval, composer, bell dot. That is the product.

---

## 13. Build order

Build in passes. Each pass must leave a running, non-broken artifact. Do not scaffold everything and fill it later.

**Pass 1 — Foundation + hero (most important).**
Tokens, both themes, type, icons, rail, sidebar, tabs, header, chat transcript, tool lines, code block, approval card, composer, queue chips, inspector. Seed the active chat. This pass alone must already look shippable.

**Pass 2 — Attention + overlays.**
Notifications (bell, pill, stack, panel), Spotlight, model picker, Info window, context menus, toasts, tooltips, shortcuts overlay.

**Pass 3 — Surfaces.**
Studio (real preview, select, annotate), Git (6 tabs, diff, commit), Settings (10 sections, live appearance), model catalog.

**Pass 4 — Workspace.**
Explorer, editor, diff, console, preview, agent dock, status bar, command palette integration.

**Pass 5 — First run + polish.**
Onboarding, 6-stop tour, mobile, every state in §7.13, accessibility, reduced motion, long-content stress, final visual QA.

If you run out of output budget: finish Passes 1–3 at full fidelity, then implement Passes 4–5 as fully designed, navigable surfaces with working shells and simplified inner controls. Never leave a screen blank or a control dead.

---

## 14. Acceptance tests

The build is accepted only if all of these pass.

1. Open at 1440×900. You see Aurora, three tabs, the auth chat, a pending approval, the composer and the bell dot. You know what needs you in 5 seconds.
2. Click “Fix the flaky test” in the sidebar. A tab activates, the transcript changes, the composer draft is preserved per chat.
3. Send “Add rate limiting to the auth callback”. The user bubble appears, the state becomes Working, tool lines stream in sequence, text streams, an approval appears. No layout jump.
4. While running, send a second message. It becomes a queue chip. Click it: Edit / Send now / Move up / Move down / Steer / Delete all work or explain.
5. Allow the approval. It resolves, tests pass, a changes row appears, the state becomes Done, the bell count updates.
6. Deny with a note in a second run. The field expands, the note is recorded, the card resolves.
7. Open the bell. The stack shows 3 blockers. Allow one: the card resolves, the count drops, the stack closes, a toast confirms.
8. Press `⌘K`, type “git”, press Enter. Git opens. Stage a file, open its diff, type a commit message, commit. History updates, ahead increments, a toast confirms.
9. Open Studio. Select an element in the light preview, write a note, attach it. The composer shows a chip; removing it updates the count. Close and reopen: state persists per Space.
10. Open Settings → Appearance. Switch to Bone, then Compact, then reduce motion. The whole app changes instantly and survives reload.
11. Open Workspace. The explorer tree, editor tabs, code, diff, console and preview all render. In the console, `git status` prints the seeded status; `clear` clears it.
12. Resize to 390. Bottom tabs appear, the chat is full-screen, the composer is sticky, nothing overflows horizontally, the tour still works.
13. Tab through the app. Focus is always visible, dialogs trap and restore focus, `Esc` closes the top layer only.
14. Reload. Theme, density, tabs, drafts, tour completion and Studio size persist.
15. Settings → About → Reset demo data. The app returns to the exact seeded state.
16. Replay the tour from Settings. All 6 stops highlight the correct elements.
17. Worst-case content: a 60-character chat title, a 120-character path, 99+ notifications, an empty Space, a failed preview. Nothing clips or breaks.
18. There are no console errors or React warnings.

---

## 15. Anti-patterns

Never ship:

- a grid of KPI cards or a “dashboard” home;
- a landing page before the app;
- glass on the chat body, sidebar and header at once;
- 6 competing accent colors;
- gradients as decoration;
- tiny 9 px labels;
- centered body text longer than two lines;
- modals stacked three deep;
- hover-only actions on mobile;
- a control that does nothing;
- a “Coming soon” panel;
- fake loading spinners that never end;
- a settings page that changes the design language;
- autoplaying motion or sound;
- emoji in the UI;
- placeholder avatars with initials on colored circles;
- “AI” sparkles.

---

## 16. Self-review before delivery

Do this, then fix what you find.

1. **5-second test.** A stranger can say: which project, what is running, what needs them, where to type.
2. **Squint test.** Blur your eyes: the hierarchy must survive — title, run, composer, one primary action.
3. **Remove one thing.** Remove the least useful element from each screen. If nothing can be removed, the screen is not finished.
4. **Worst-case test.** Long titles, long paths, 0 items, 99+ counts, one-letter names, non-Latin text, 200% zoom.
5. **Both themes.** Every screen, every state, every hover and focus. No invisible text.
6. **Both motion settings.** Reduced motion must remove transforms and loops, not break layout.
7. **Keyboard-only pass.** Complete the main loop without a mouse.
8. **Reload pass.** Persist everything promised.
9. **Code hygiene.** No unused imports, no console logs, no TODOs, no dead components.
10. **Taste pass.** Compare a screenshot to Apple/Anthropic/Linear. If it looks like a template, redesign the offending region — usually the spacing, the type scale, or the number of borders.

---

## 17. Delivery format

### Single-file (preferred)

```
index.html
```

Structure inside the file:

1. `<head>`: title `Kern`, meta viewport, `color-scheme`, theme-color, Google Fonts preconnect + stylesheet, one `<style>` with tokens, reset, primitives, screens, states, responsive, reduced motion.
2. `<body>`: `<div id="root">`.
3. Pinned scripts: React 18 UMD, ReactDOM 18 UMD, Babel Standalone.
4. One `<script type="text/babel">` with, in order:
   - `demo` data;
   - `Icon` + marks;
   - primitives (Button, IconButton, Pill, Tooltip, Menu, Dialog, Toast, Segmented, Toggle, Field, Kbd, Skeleton, EmptyState);
   - store + persistence;
   - screens (Onboarding, Chat, Notifications, Spotlight, ModelPicker, Studio, Git, Settings, Workspace, Mobile);
   - shell + router;
   - `createRoot(...).render(<App />)`.
5. A top comment: `Kern — frontend demo — open index.html. No network. No backend.`

### Multi-file (if supported)

```
src/
  main.tsx
  app/App.tsx, Shell.tsx, router.ts
  design/tokens.css, base.css, primitives.css, screens.css
  data/demo.ts, types.ts
  state/store.tsx, persistence.ts
  components/Icon.tsx, marks.tsx, primitives/*.tsx
  screens/Chat/*, Workspace/*, Git/*, Settings/*, Studio.tsx, Spotlight.tsx, Onboarding.tsx, Mobile.tsx
```

No dependency beyond React, ReactDOM and the build tool. No CSS framework.

---

## 18. Final instruction

Build the interface, not a description of it.

Start with the shell and the hero chat. Make the first viewport unforgettable: warm graphite, bone type, one ember signal, a run that is visibly alive, a composer that invites the next request. Then earn the rest of the app with the same care.

When you must choose between adding a feature and making the current screen flawless, make the current screen flawless.

**Ask, watch, approve, continue.**
