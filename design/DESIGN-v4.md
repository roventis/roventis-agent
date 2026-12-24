# Roventis Design System v4

Professional desktop software look. Character (Vex panel/pet) unchanged in v4.0.0;
all effort on the software chrome around it.

## Principles
- Neutral slate surfaces, elevation by lightness + hairline borders (dark-mode skill).
- One accent: red `#E5484D`, primary actions and active indicators only.
  Violet `#7C6CF0` rare (assistant label, skill chip). No gradients, no glow orbs, no emoji icons.
- Hierarchy by size/weight/color: one primary read per screen (design-hierarchy skill).
- 4pt spacing grid, radius scale 6/8/10/12/14, type 11/12/13/14/16/20/24, weights 400/600/700.

## Tokens
| Token | Value | Use |
|---|---|---|
| bg | `#0B0D12` | window |
| surface | `#12151D` | sidebar, mode bar, cards |
| raised | `#171B26` | buttons, inputs, bubbles |
| overlay | `#1B202C` | hover, badges, toast |
| border | `#262C3D` | component borders |
| hairline | `#FFFFFF14` | dividers, card edges |
| text | `#ECEEF4` | primary text |
| muted | `#9AA3B5` | secondary text |
| faint | `#6B7488` | captions, section labels |
| accent | `#E5484D` | primary button, active tab bar, switch on |
| accent-hover | `#F2555A` | primary hover |
| danger-bg / danger-text | `#2A171C` / `#F08A8E` | delete, deny |
| success | `#3FB68B` | ready dot |
| warn | `#E8A33D` | working dot, approval, tool label |

Contrast (on bg): text 15.9:1, muted 7.4:1, faint 4.6:1, accent-text on raised 4.8:1.
White on accent 3.9:1 — large/bold button label only.

## Components (src/main.rs, Slint)
- `GlassBtn` — primary (solid accent) / secondary (raised+border) / danger / disabled, 36px, radius 8, hover states.
- `Pill` — nav/tab: transparent, hover overlay, active raised + 2px accent indicator bar.
- `Switch` — 40x22, accent when on, animated knob.
- `SectionLabel` / `FieldLabel` / `Divider` / `Badge` — settings/dashboard structure.
- Cards/modals: surface, radius 12–14, hairline border, dimmed scrim.
- Status bar: state dot (Ready/Working), status text, version + "Local only" badges.
- Message rows: role label (YOU red / VEX violet / TOOL OUTPUT amber) + 14px body.
- Approval card: amber border, exact action text, Approve primary / Deny danger.

## Layout
- Window 1240x800, min 1024x680. Sidebar 292px.
- Character panel geometry frozen: 248x292 at (24,24) — WebView2 overlay contract.
- Mode bar is a surface strip; composer is a raised card; attach row + status bar below.

## Skills applied
ui-design-system, dark-mode, design-hierarchy, interface-design,
agency-desktop-app-engineer, typography-first, design-token-contrast,
native-feel-cross-platform-desktop, micro-interaction.
