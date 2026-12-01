# Design system

Kern is a local control room for a coding agent, not a dashboard. The chat is the
primary surface; navigation, attention and tools stay quiet around it. The visual
identity is carbon and warm white with smoked liquid glass, precise typography and
restrained motion.

## Principles

1. **The conversation is the product.** Navigation and chrome never compete with
   the transcript.
2. **Attention is a signal, not a screen.** Inbox counts, the bell, and the status
   avatar appear only when something needs the user.
3. **One system.** Geometry, spacing, type and colour come from tokens; avoid
   one-off styles.
4. **Calm by default.** Motion confirms state changes but is short, interruptible
   and disabled when the user asks for reduced motion.
5. **Bilingual by construction.** Every visible string is translated through the
   shared dictionary; layouts allow for longer French labels.

## Themes and tokens

The UI exposes preferences in `ui/src/kern/themePrefs.ts`:

- **Theme:** `obsidian` (dark, default) or `bone` (warm light).
- **Accent:** ember, cobalt, jade, violet, amber, crimson; each has a dark and a
  light variant.
- **Density:** comfortable or compact.
- **Motion:** full, reduced or off.
- **Extras:** status-reactive emblem and subtle settle chimes.

Preferences are stored under `kern.ui.prefs.v1` and applied as `data-theme`,
`data-accent`, `data-density`, `data-motion` and `data-shell` attributes on the
document root. The favicon and the `theme-color` meta tag follow the active accent
and theme.

Tokens live in `ui/src/kern/shellTheme.css`, `shellMotion.css` and `kern.css`. Use the
existing custom properties (`--text-*`, `--state-*`, `--surface-*`, `--font-*`)
rather than literal colours.

## Typography

- **Instrument Sans** for interface and body copy; the variable WOFF2 is self-hosted
  so metrics are identical on every platform.
- **Instrument Serif** is available for editorial display accents.
- **Inter** is the fallback UI face; **JetBrains Mono** is used for code, paths,
  identifiers and telemetry.
- Uppercase micro-labels use tracking and a smaller size; body copy stays at a
  comfortable reading size. Numerals in counters and meters are tabular.
- Do not hardcode font stacks outside the token layer.

## Geometry and surfaces

- Squircles and soft radii for floating layers; hairline borders for structure.
- Three material levels: chrome, floating (popovers, menus), and sheet (full-screen
  tools). Glass uses `backdrop-filter` with a solid fallback.
- Shadows are soft and directional; avoid glows except for status.
- The rail, navigator, chat and dock form a stable four-column shell. Panels resize
  without shifting the transcript.

## Components

- **Composer:** floating bar with inline model, agent and attachment controls; the
  queue is visible above the input and editable in place.
- **Timeline:** turns group exploration, changes, commands and reasoning. Tool rows
  are summaries, not raw logs; code blocks are copyable.
- **Approvals:** inline cards with the permission scope and a deny-with-note path.
- **Status:** model logo plus a state glyph (working, needs attention, done,
  failed, read-only, idle). The glyph animates only on state changes and stops when
  off screen or motion is reduced.
- **Studio:** split preview with a selectable inspector; comments become composer
  chips. Never opens a second copy of the project.
- **Settings, Git and RE Workbench:** full-screen surfaces with a back action; they
  are lazy-loaded.
- **Mobile:** chats, chat, inbox, spaces and settings tabs; Studio and Git stay on
  desktop.

## Motion

Motion follows the settle language: short decelerating entrances, damped error
shakes, and mechanical number ticks. Use springs or cubic-bezier curves already in
`shellMotion.css`; do not add long decorative loops. Every animation must respect
`data-motion="reduced"` or `"off"` and `prefers-reduced-motion`.

## Sound

Settle chimes are synthesized with Web Audio and are user-controlled. Keep them
short, dry and quiet; sound is feedback, never decoration.

## Copy

Interface copy is calm, terse and specific. Name the object and the action. Errors
say what failed and what to do next. Do not expose internal prompts, tokens or
provider payloads. Add every string to both `fr` and `en` dictionaries in
`ui/src/i18n.ts`.

## Accessibility

- Use semantic buttons and links; keep visible focus.
- Dialog and popover surfaces trap focus and close on Escape.
- Do not rely on colour alone for status; pair it with text or a glyph.
- Maintain WCAG AA contrast for text and controls in both themes.
- Respect reduced motion, keyboard navigation and touch target sizes.
- Provide `aria-label` for icon-only controls; translated labels are preferred.

## Responsive rules

The desktop shell collapses below 820 px to the mobile tab bar. The navigator and
dock become drawers; the composer remains anchored. Full-screen tools use the
viewport with safe-area padding. Test with long French labels, long file paths and
unbroken model identifiers.
