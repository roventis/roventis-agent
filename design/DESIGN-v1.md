# Roventis Agent — UI Design Spec (Figma-ready)

Status: **Figma NOT connected yet — no Figma file exists.** This spec + `tokens.json`
map 1:1 to Figma frames/variables/components so frames can be created the moment
Figma connects. The Slint GUI implements this spec; screenshots are compared against it.

Skills applied: figma-designer (semantic tokens, component states, auto-layout spacing),
ui-design-system (tokens + handoff), interface-design (tool/dashboard craft, not marketing),
sci-fi-interface (dark HUD orb/status), ui-ux-pro-max (hierarchy, contrast, states),
design-hierarchy (primary/secondary reads), dark-mode (elevation via lightness).

## Hierarchy (what is read first)
1. Primary: conversation + input + Send. 2. Secondary: mode switcher, approval card
(when present it becomes primary — amber, above input). 3. Tertiary: sidebar sessions,
status bar. Strongest color (accent blue) only on Send, orb, user bubble, primary buttons.
Amber reserved for busy/approval — never decoration.

## Frames (1180×760 unless noted)
1. **Main chat** — sidebar 250 (orb+title, New chat, sessions, TTS/wake toggles, Delete,
   Settings) · mode row (Mode combo, hint, What's-on-screen) · message list (bubbles:
   user accentSoft, assistant/tool surfaceRaised, role label accentText 12/700) ·
   input 68 + Send/Mic/Stop · status caption.
2. **Voice orb / listening** — orb green (orbListening) + status "Listening… speak now";
   busy state orb amber; idle blue. Mic button is push-to-talk; wake toggle in sidebar.
3. **Pilot master control** — mode=Pilot, hint "Esc-Esc stops", tool cards show element
   names from UIA tree, approval card before click/type.
4. **Multi-Agent** — transcript with ▶ Planner / ▶ Coder / ▶ Reviewer section labels.
5. **Settings** — modal 640×620 over dim scrim: backend, endpoint, model, GGUF path,
   workspace, auto-approve (danger), vision, Test connection + result, model note, Save/Cancel.
6. **Approval card** — warnBg fill, warn border, exact command/path in body text,
   Approve (primary) / Deny. Default focus concept: Deny is the safe choice.

## Components + states
- Button: default / primary (accent) / disabled (busy) — Send disabled while busy, Stop enabled only while busy.
- Orb: idle blue / busy amber / listening green; "R" glyph; 300ms color transition, no other animation (lightweight).
- Bubble: user / assistant / tool variants; tool text truncated in UI, full result to model capped separately.
- Session row: default transparent / selected #1D2735; title elides.
- Toggle: TTS, wake word, auto-approve (label carries "(dangerous)"), vision.
- Status bar: backend · model · endpoint · workspace; errors replace it transiently.

## Tokens
See `tokens.json` (color/spacing/radius/type/layout). Spacing scale 4/8/10/14/20,
radius 6/10/14, type 17/700 title, 14 body, 12/700 label, 11 caption.
Contrast: text #E6EDF3 on bg #0E1116 and muted #8B98A9 on surface both pass AA for
their sizes; accentText on surfaceRaised for labels only.

## Figma build order (when connected)
Variables from tokens.json → text styles → components (Button, Orb, Bubble, SessionRow,
Toggle, ApprovalCard) with states → 6 frames above with auto-layout → screenshot-verify
against app screenshots in ../screenshots/.

## Figma file (created + screenshot-verified)
- File: https://www.figma.com/design/aiwZHNdlz33SzlQ5MLabVx ("Roventis Agent — UI Design", key aiwZHNdlz33SzlQ5MLabVx)
- Frames: 1 Main Chat `2:2` · 2 Voice Orb Listening `2:44` · 3 Pilot Master Control `2:81` · 4 Multi-Agent `2:127` · 5 Settings `2:169` · 6 Approval Card + Components `2:214`
- Verified: get_screenshot on main/pilot/settings, saved screenshots/figma-main.png, figma-pilot.png, figma-settings.png; inspected visually, no layout defects.
