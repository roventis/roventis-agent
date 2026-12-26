# Design System v8 — whole-software redesign

Beyond v7 polish: themeable architecture + advanced options + motion system.

## Tokens (src/appearance.rs -> Slint Theme global)
- Theme variants: midnight / graphite / abyss / ember (bg/surface/raised)
- Accents: crimson / violet / emerald / gold / frost (primary/active only)
- Density comfortable/compact · font small/medium/large (12/13/15px)
- Sidebar collapse 292<->96px animated · orb style classic/rings/minimal
- Performance mode: motion off + orb timer stopped

## Motion (60fps-minded)
Opacity/transform only, 90/200/320ms by speed setting (off/reduced/
normal/lively); reduced-motion always wins (0ms). Modal fade+rise,
toast slide-in, sidebar width, orb state radius/colour easing, hover/
pressed, progress width, typing indicator, switch thumb. No layout
thrash animations; list stagger via entrance fade on rows/modals.

## Layout/navigation
Sidebar (orb/brand/sessions/switches, collapsible) + top mode bar +
content + composer + status bar. Modals share ModalHeader + entrance.
Advanced options live at top of Settings, apply live, Save persists.

## UI language
Main labels EN / Hindi / Kannada / Portuguese (src/appearance.rs table,
English fallback). Reply language stays separate (en/hi/pt).
