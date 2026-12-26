# Design System v9 — clean, friendly, fixed compact
Window: fixed 1280x800, min=max=preferred (non-resizable, no maximize drift),
all screens screenshot-audited at exactly 1280x800, modals fit inside.
Themes: daylight (light) / midnight / graphite / abyss / ember / auto
(OS light-dark: Windows AppsUseLightTheme registry, GTK_THEME hint elsewhere).
Theme gallery preview cards + accent swatches + custom #RRGGBB accent.
Tokens (src/appearance.rs): bg/surface/raised/overlay/hover/border/text/
muted/faint/accent/light — every theme AA-tested (text >=7:1, muted >=4.5:1).
Clean: sidebar character skin/emote behind "Character options" collapsible,
plain-language labels, 40px primary targets, 38px icon buttons, one primary
action per screen, friendly empty state, 3-step welcome, Settings
Simple/Advanced tabs, plain errors with Fix action, gradient-mesh backdrop
subtle, glass scrim modals, smooth Theme.anim transitions, reduced-motion wins.
Restart: status-bar + Settings "Restart app" (confirm when busy, chats/settings
kept) and separate "Restart model runner".
Skills A-to-Z applied: ui-design-system (tokens), ui-ux-pro-max (hierarchy),
radix-ui-design-system (component states), dark-mode + dark-mode-converter
(light theme), design-token-contrast + high-contrast (AA tests),
animated-focus (focus/hover), micro-interaction + framer-motion +
motion-designer + motion-design + interaction-design + antigravity-design-expert
(transitions/orb), onboarding (3-step), design-states (empty/loading/error),
design-theme-guide + obsidian-theme-designer (theme gallery),
design-tokens-sync (tokens.json), mobile-friendly (targets/readability),
agency-desktop-app-engineer, rust/rust-review, github-release-assistant.
