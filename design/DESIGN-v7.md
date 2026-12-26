# Roventis Design System v7 — million-dollar desktop polish

Linear/Raycast/Arc-grade restraint in native Rust + Slint. Character paused;
orb HUD is the brand motif. Every screen screenshot-audited (see
`screenshots/v7-*.png`, before: `v7-before-*.png`).

## Principles
- One accent (red) for primary/active only; violet rare; semantic colours only
  for state. Elevation by lightness + hairline + soft shadow, never glow soup.
- Concentric radius: outer = inner + padding (better-ui). Optical alignment
  for icon+label pairs; hit areas ≥32px, primary actions 36px.
- Motion 120–220ms ease-out, hover/pressed on every control, typing dots +
  orb respect reduced-motion (micro-interaction / motion-design).
- Glass restrained: translucent scrim + shadowed modal cards, no blur cost
  in the software renderer (glassmorphism, adapted).

## Tokens
| Token | Value | Use |
|---|---|---|
| bg | `#08090D` | window |
| surface | `#0F1117` | sidebar, top bar, cards |
| raised | `#161923` | buttons, inputs, rows |
| overlay | `#1C202E` | hover, badges, toast |
| border | `#252B3A` | component borders |
| text | `#F2F4F8` | primary (18.1:1 on bg) |
| muted | `#A6AEC2` | secondary (8.5:1 on surface) |
| faint | `#7D8699` | captions/labels (5.2:1 — WCAG AA) |
| accent | `#E5484D` | primary/active; white label 3.9:1 = large/bold only |
| violet | `#A79DF5` | assistant label (7.9:1) |
| success / warn | `#3FB68B` / `#E8A33D` | state (7.4:1 / 8.8:1) |

Radius 8/9/10/12/16 · 4pt spacing · type 11/12/13/14/16/19/24/28,
weights 400/500/600/700, letter-spacing on caps labels only.

## Components (src/main.rs, Slint)
- `Icon` — custom 24px stroke set, 1.8 stroke, round caps, 34 glyphs drawn
  as Slint Paths. No emoji, no text-only primary buttons.
- `LogoMark` — orb-in-tile brand mark (sidebar, onboarding, messages, pet);
  same art as `assets/icon.png` / `assets/icon.ico` (exe + window icon).
- `GlassBtn` — icon+label, primary/secondary/danger/disabled, hover/pressed,
  primary soft shadow. `IconBtn` — 32px ghost icon button.
- `Pill` — icon+label nav, active raised + red indicator. `Switch` — shadowed
  knob, hover states. `Badge` — optional icon. `ModalHeader` — icon chip +
  title/subtitle + close, one pattern for settings/dashboard/models/palette/help.
- Chat: avatar marks, user bubbles inset, role caps labels, typing indicator.
- Empty state: orb motif + suggestion cards. Toast: check icon + shadow.
- Palette (std-widgets): dark scheme, accent selection/scrollbar colour.

## Skills applied (contribution)
- ui-design-system — tokens/component architecture. ui-final-polish — hierarchy,
  spacing rhythm, anchored actions. better-ui — concentric radius, optical
  alignment, shadow-vs-border, press feedback.
- design-token-contrast + color-accessibility — measured AA ratios above.
- typography-first — scale/weights/caps tracking. dark-mode — elevation by
  lightness. glassmorphism — restrained scrim/shadow adaptation.
- micro-interaction + motion-design — 120–220ms ease-out, reduced-motion.
- dashboard-design — modal header/grid hierarchy. agency-desktop-app-engineer —
  native feel, footprint, updater trust. icon design — single stroke grid.
- rust/rust-review, github-release-assistant/management — ship pipeline.
