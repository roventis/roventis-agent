# Roventis Agent — UI Design v2 "VEX" (evil anime character HUD)

Figma: https://www.figma.com/design/aiwZHNdlz33SzlQ5MLabVx (v2 frames added)
Character: **Vex** — original small evil anime demon, real-time Three.js.
Not Marvel Ultron, not any existing anime character. Procedural geometry only.
v1 spec preserved in DESIGN-v1.md.

## v1 audit (what was wrong)
Flat single-tone panels, generic blue accent, no depth/gradient/glass, weak type
hierarchy, std-widget buttons/checkboxes unstyled, orb was a letter in a circle,
huge dead space, mode combo buried, no empty state, no motion except orb color.
Read as a form, not a character-led agent.

## v2 direction
Ethereal-glass meets evil HUD: OLED near-black violet bg, radial red/violet glow
orbs behind glass panels (translucent fill + 1px light hairline + soft shadow),
red (#FF2A3C) = Vex/primary/danger, violet (#8B5CF6) = secondary/system,
magenta highlights sparingly. Character is the signature: sidebar top, large,
talking; speech bubble carries instant-command + approval text.

## Tokens (tokens.json, contrast measured)
text #F5EEFF on bg #07050D = 17.9:1 · muted #B8A9CC = 9.3:1 ·
accentText #FF5C6C = 6.8:1 · violetText #C4B5FD = 11:1 · warn #FBBF24 = 12.1:1
(all AA+ for their sizes; high-contrast skill).
Type: display 26/800, title 17/700, body 14/400, label 11/700 caps, caption 11.
Radius 8/12/16/20. Spacing 4/8/12/16/24.
Motion: micro 120–220ms ease-out; character idle float 3.2s sine;
reduced-motion toggle kills float/particles/transitions.

## Character "Vex" — design sheet
Chibi proportions (head ≈ 55% of height), pale skin, huge spiky black-violet hair
with red tips, curved demon horns (dark red), big glowing red anime eyes (white
highlight, lash line, angry brow), small nose, evil smirk with fang; mouth opens
for lip-sync. Outfit: black high-collar coat, red trim, glowing red core gem,
tattered cape, small arms/claw hands, tiny boots, floating, red aura particles +
ground glow ring. Toon shading (3-step gradient map) + inverted-hull outlines.
Expression sheet = 8 states, wired to real events:
idle (float/blink/eye-follow/smirk) · listening (tilt, wide eyes, ring pulse) ·
thinking (narrow eyes, look up, violet aura) · speaking (mouth lip-sync, nods) ·
tool (darting eyes, arm gesture, fast particles) · approval (lean in, amber ring,
bubble) · error (head shake, dim red) · pilot (reticle eyes, cape flare).
Click Vex = push-to-talk; speech bubble shows status/instant replies.

## Screens
1 Main: sidebar glass (Vex panel + name/state, gradient New chat, sessions,
  custom switches) · mode pills with icons · glass message cards · approval
  card · glass composer, gradient Send · status bar.
2 Voice: Vex large, listening ring, bubble transcript.
3 Pilot: reticle eyes, element card, Esc-Esc banner.
4 Multi-Agent: Planner/Coder/Reviewer glass sections.
5 Settings: glass modal, sectioned, reduced-motion toggle.
6 Approval/components sheet. Empty state: Vex greeting + suggestion chips.

## Integration honesty
Three.js needs WebView2 (user explicitly asked Three.js): wry child view for
character panel ONLY; rest native Slint. Win11 normally ships WebView2 runtime.
If unavailable/non-Windows: labelled fallback panel, never fake 3D.
character/preview.html runs standalone offline (Three.js MIT bundled locally).
