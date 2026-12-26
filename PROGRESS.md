# Roventis Agent — Progress

## v9.0.0 Clean friendly redesign (2026-12-26)
Fixed compact 1280x800 non-resizable window (min=max=preferred), sidebar
248px/orb 204px/top-bar compact so nothing clips; 12 screenshots v9-*.png
all exactly 1280x800 audited (main/light/empty/settings simple+advanced/
onboard/restart/models/dashboard/palette/help/approval/update).
Themes daylight/midnight/graphite/abyss/ember/auto + gallery cards +
accent swatches + custom hex; tokens extended text/muted/faint/border/
overlay/hover/light, AA tests all themes. Clean sidebar (Character options
collapsible), plain labels, 40px targets, 3-step welcome, Settings
Simple/Advanced tabs (advanced block gated), plain_error() Fix actions,
gradient mesh backdrop, Palette light/dark sync. Restart app (status bar +
Settings, confirm-if-busy modal, spawn new instance + exit, session kept)
+ Restart model runner separate. Tests 111 lib passed/1 ignored.
Skills A-to-Z: ui-design-system, ui-ux-pro-max, radix-ui-design-system,
dark-mode, dark-mode-converter, design-token-contrast, high-contrast,
animated-focus, micro-interaction, framer-motion, motion-designer,
motion-design, interaction-design, antigravity-design-expert, onboarding,
design-states, design-theme-guide, obsidian-theme-designer,
design-tokens-sync, mobile-friendly, agency-desktop-app-engineer,
rust/rust-review, github-release-assistant/management.
Windows launch NOT TESTED.

## v7.0.0 Million-dollar UI/design (2026-12-26)
Design System v7 (design/DESIGN-v7.md + tokens.json): deeper slate
bg #08090D/surface #0F1117/raised #161923, concentric radius 8-16,
soft shadows, type 11-28 weights 400-700, measured WCAG AA
(text 18.1:1, muted 8.5:1, faint 5.2:1, white-on-accent 3.9:1
large/bold only). Custom 34-glyph stroke Icon component (Slint
Paths, 24px grid, 1.8 stroke), LogoMark brand (sidebar/onboarding/
messages/pet), assets/icon.png+.ico (window icon + Windows exe
icon via build.rs winresource, ProductName/CompanyName set).
GlassBtn/Pill icon+label hover/pressed, IconBtn, ModalHeader one
pattern (settings/dashboard/models/palette/help), chat avatars +
inset user bubbles + typing dots, empty-state orb + suggestion
cards, toast check+shadow, model/palette/session row hover,
std-widget Palette accent/selection. QA hooks extended:
ROVENTIS_SCREEN=approval|update|toast|templates. Screenshots
v7-{main,empty,models,dashboard,settings,palette,help,onboard,
update,approval,toast}.png + v7-before-{main,models}.png.
All v6 features/safeguards preserved, character paused.
Skills applied: ui-design-system, ui-final-polish, better-ui,
design-token-contrast, typography-first, dark-mode, glassmorphism
(restrained), micro-interaction, motion-design, dashboard-design,
agency-desktop-app-engineer, icon design, rust/rust-review,
github-release-assistant/management.
Windows launch NOT TESTED.

## v6.0.0 Easy model selection + auto-update + professional repo (2026-12-26)
New src/models.rs: GGUF scan (Downloads/Documents/LM Studio/app/
removable drives incl pendrive, depth-3 bounded), quant/params parse,
fit badge 16GB+RTX3050 (fits/tight/too-big), context estimate, search/
sort/filter, favourites/recent, download catalog (Qwen3-8B abliterated
5.49GB default, 4B 2.5GB, 1.7B 1.28GB, 14B 9GB, license shown, explicit
click via setup resumable flow), load presets precise/balanced/creative
+ GPU layers/context/threads runner args (setup::Runner::start_with),
profiles save/switch, unload/free RAM, context meter, prompt templates,
branching helper, per-mode model map, settings+profiles export (secret
stripped)/import validation, perf overlay helper. UI: red Models button
+ picker modal (screenshot v6-models.png, 3 seeded models, badges
verified), palette +5, instant models/templates/export settings.
Auto-update obvious (public repo): default ON toggleable, startup check,
banner version+changelog (v6-update-banner.png), one-click download
progress, SHA256 refuse-unverifiable, apply-on-restart, backup+Rollback
button, manual check, last-checked persisted. Verified public via gh:
PUBLIC, latest v5.0.0 assets exe/zip/sha256 (unauth API rate-limited
from VM IP, labelled). Repo professional: README hero/badges/table/
install/FAQ links, docs/{MODELS,AUTO-UPDATE,FAQ}.md, CHANGELOG,
CODE_OF_CONDUCT, SECURITY, issue/PR templates, CONTRIBUTING refresh,
gh description/topics/homepage. LICENSE exists: proprietary/all-rights-
reserved pending owner decision - kept unchanged, NOTICE Apache
attribution kept. Tests: 99 lib passed/1 ignored locally (quota blocked
full bin link once; CI runs all), fmt+clippy -D warnings clean.
Skills applied: optimization-gguf (quant/fit), inference-serving-
llama-cpp (runner args ngl/ctx/threads), local-llm-expert +
huggingface-local-models + localaipicks (catalog/sizes), streaming-
llm-responses (existing SSE + context meter), agency-desktop-app-
engineer + ui-design-system/dark-mode/design-hierarchy (picker in v4
system), rust/rust-review, github-release-assistant/management,
security-threat-model (export secret strip, update verify).
Deferred labelled: drag-drop file add (path add shipped), catalog
download reuses setup flow for default model (other catalog entries
show size/license then setup), per-mode auto-load on mode switch
(map stored, manual select), tok/s after test prompt (test connection
shipped), signed exe. Windows launch NOT TESTED.

## v5.0.0 OpenUltron feature base, clean-room (2026-12-26)
Feature ideas from OpenUltron README + ultron-v1.1.0 release notes only
(Apache-2.0, codeWithNitish01, OpenJarvis upstream credit in NOTICE);
no OpenUltron code/binaries run, built, imported or copied. Character
paused/untouched (zero diff in character/), design v4 slate+red kept.
New src/v5.rs (1301 lines): neural orb HUD 10 states (idle/wake/
listening/thinking-easy/normal/hard/tool/speaking/done/error, eased,
reduced-motion, orb demo tour, classic/character HUD toggle), thinking
effort easy/normal/hard (prompt + max_tokens 512/1536/4096) + in-chat
status timeline frames, routines.json "when I say X, do Y" (approval
every run, list/delete), PC care (status detail, startup registry Run
keys read-only, temp size/clear-with-approval, close app with approval,
app usage labelled unavailable), news RSS free no-key (BBC/Google News),
timers/alarms (duration + clock), reply language EN/Hindi/Portuguese,
screen explain local-vision-only labelled unavailable otherwise.
Hardening: per-tool timeout enforcement (cut off + reported, kill-on-
drop), memory.md single reader/writer lock + Windows-safe retry rename
(config/reminders/routines same atomic write). Wired: instant commands,
11 new tools (39 total), palette 39 commands (+17), Settings/Dashboard.
Tests: 103 passed, 1 ignored (93 lib + 10 integration; new: routines,
effort/orb, news parse, timer parse, pc-care guards, screen gating,
timeout enforcement, instant parse). fmt + clippy -D warnings clean
(Linux). Screenshots screenshots/v5-main.png + v5-orb-{listening,
thinking-hard,tool,speaking,error}.png via Xvfb (libxkbcommon-x11
installed). Excluded labelled in README gap table: Android, QR/Tailscale
phone link, Telegram, Gmail/Calendar, Voice ID, webcam cloud vision,
cloud key router/Ollama, humanoid look. Skills: ui-design-system,
agency-desktop-app-engineer, dark-mode, design-hierarchy,
interface-design, micro-interaction, native-feel-cross-platform-desktop,
routines, daily-news-report, rust/rust-review,
github-release-assistant/management. Windows launch NOT TESTED.
Disk quota: cleared cargo registry cache + 2 stale target/ caches
(freellm-setup, rea-video-rs; both regenerable) to link locally.

## v4.0.0 professional design overhaul (2026-12-23)
Owner: character later, software design first. Design System v4
(design/DESIGN-v4.md + tokens.json): slate surfaces, single red
accent, no gradients/glow/emoji, rebuilt buttons/pills/switches/
labels/badges, mode-bar strip, status bar, modal empty states,
1240x800 min 1024x680. Character panel geometry frozen, features
preserved. Screenshots v4-*.png via Xvfb + ROVENTIS_SCREEN hook.
Skills: ui-design-system, dark-mode, design-hierarchy,
interface-design, agency-desktop-app-engineer, typography-first,
design-token-contrast, native-feel-cross-platform-desktop,
micro-interaction. Windows launch NOT VERIFIED.

## v3.2.0 ultra Vex (2026-12-22)
Kaggle octree512/steps60 shape 431s + Paint 4686s: 1,057,798 faces
-> 401,962 in app (ratio 0.38 UV-preserved), GLB 13.8MB, enhanced
2048 texture + bump, v3.1 shading. Fingers separated, dress/leg
detailed, face straight, ears/nose clear; eyes/lips weak, vest
noisy. Screenshots ultra32-*. Windows launch NOT VERIFIED, RTX fps
unmeasured.

## v3.1.0 character detail pass (2026-12-22)
Anti-clay: 120,140 -> 301,862 faces in app (ratio 0.5 from 603,724
clear-face source, UV-preserved), 2048 texture contrast/saturation/
unsharp, derived 1024 bump, harder key/cross/rim, ambient/env wash
down, fake-AO vertex tint, anisotropy 16. Before/after screenshots
front/face/hand/leg in screenshots/detail-*. Dress/leg/shade/ear/nose
sharper; fingers/lips still geometry-limited. Ultra regen bundle notes
kaggle-vex/ULTRA-DETAIL-REGEN.md ready, not run (needs fresh Kaggle).
Windows launch NOT VERIFIED.

## v3.0.0 detail upgrade (2026-12-22)
Dashboard live stats, Ctrl+K palette (22 cmds), diagnostics (10 checks),
doc search RAG-lite, scheduled tasks, GGUF model switcher, chat export
md/html, session search, attach-file preview, reply token/speed stats,
toasts, onboarding wizard, help overlay, audit timeline + screenshot
gallery in dashboard, Vex skins x5 + emotes x5 + speech history.
detail.rs ~1700 lines + 12 tests. Deferred: true drag-drop, global
Ctrl+K while typing, Windows CPU%, rigged emotes. Windows launch NOT
VERIFIED.

- Percent: 100% (15/15; Figma removed per user)
- Stages done: 15/15
- Repo: https://github.com/roventis/roventis-agent (private)
- Tests: 80 passed, 1 ignored. CI GREEN all jobs:
  -D warnings clean, fmt clean (Linux). Windows CI is the real test.
- Windows launch on user PC / GPU / real Qwen / voice / Pilot / WebView2
  embed / pet / hotkey / tray: NOT VERIFIED on user PC yet.

Stages (15):
1. Design audit + v2 tokens — DONE (design/DESIGN.md, tokens.json, contrast measured)
2. Three.js realistic Vex v3 — DONE (real proportions, face/hair cards, PBR
   canvas textures, Forma hard-surface parts, 8 states, lip-sync, mouse-follow,
   blink, aura, preview.html offline, full-body + face + state screenshots;
   realistic-stylized, not scanned photoreal)
4. GUI redesign Slint — DONE (glass/gradient red-violet, mode pills, custom
   switches/buttons, empty state, settings, setup banner, status)
5. Motion + character state wiring to real events — DONE
6. Screenshot QA — DONE for character (8 states inspected); app screenshot
   NOT captured locally (libxkbcommon-x11 missing in this VM) — CI/Windows pending
7. Tests + exe/zip — tests DONE; exe via GitHub CI windows-build + release
8. Security re-check + README/skills — DONE (see security/REPORT.md addendum)
9. One-click model setup — DONE (detect, resumable 5.49GB download, disk
   check, llama.cpp runner start/stop, health; mock-tested, no 5.49GB here)
10. Desktop pet — DONE (transparent always-on-top, drag, click-talk,
    right-click menu, position memory; Windows cfg, fallback elsewhere)
11. Skills system — DONE (5 bundled, folder/zip install, traversal-safe,
    auto+manual, chip, guardrail injection; tests)
12. Auto-update — DONE (GitHub Releases, SHA256 refuse-mismatch, backup,
    rollback, never silent; private-repo token/public note in README)
13. Summon hotkey + tray + start-with-Windows — DONE (Alt+Space configurable,
    conflict-safe, tray menu, registry opt-in; Windows cfg)
14. Memory brain — DONE (memory.md local, extraction, secret filter, recall,
    undo/forget/export, toggle; tests)
15. Evil voice personality — DONE (deep SAPI pitch, laugh/taunts, intensity
    normal/evil/full-villain default evil, preview, mute; original lines)
16. Full browser clicking — DONE (CDP Chrome/Edge, snapshot/click/type/scroll/
    tabs, sensitive approval, password/card/OTP refusal, CAPTCHA stop,
    audit log; unit tests, integration ignored without Chrome)

Skills read+applied (how-applied):
- UI/design: figma-designer, ui-design-system, interface-design,
  sci-fi-interface, ui-ux-pro-max, design-hierarchy, dark-mode,
  native-feel-cross-platform-desktop, agency-desktop-app-engineer,
  high-end-visual-design, antigravity-design-expert, cinematic-ui-ux,
  motion-designer, motion-design, ui-motion, micro-interaction,
  glassmorphism, gradient-design, design-system, typography,
  typography-first, better-typography, high-contrast
  → tokens, glass panels, gradient accents, pills, switches, contrast ratios.
- Character/3D: threejs-webgl, threejs-fundamentals, threejs-animation,
  threejs-3d-generator (Tripo rejected: paid/key; procedural instead),
  threejs-lighting, threejs-shaders, threejs-interaction, threejs-textures,
  agency-3d-scene-developer, character-model, character-animation-qa,
  svg-character-animation, mascot-studio, character-design-sheet
  → toon gradient-map, outlines, aura particles, state expression sheet.
- Features: inference-serving-llama-cpp, optimization-gguf (GGUF/runner),
  building-plugins (SKILL.md system), github-release-assistant +
  github-release-management (CI/release), codex-pet (pet states/menu).
- Core: long_work_checkpoints, rust, rust-engineer, rust-async-patterns,
  streaming-llm-responses, local-llm-expert (Ollama rejected),
  building-multiagent-systems, building-agent-tools, computer-use-agents,
  securing-agentic-ai-tool-invocation, llm-app-security,
  cloudflare-security-audit (own code only).
Cloud design/STT/TTS services: not used. ₹0. No model files in git.

CI final: https://github.com/roventis/roventis-agent/actions/runs/50855119608
— test (windows) success, test (ubuntu) success, windows-build success.
Exe 11MB, zip 6.2MB (CI artifact, dist/). Release v2.0.0 via tag workflow.

## v2.2.0 — generated Vex model (2026-12-21)
- Kaggle 2xT4 Hunyuan3D-2 shape: 552,678 faces, 9.95MB, untextured grey.
  TripoSR alternate: 164,368 faces, 3.29MB vertex-colour (MIT), colour smeared.
- Colour: concept-image projection onto Hunyuan vertices (front-facing
  sample, darkened back, background filled) — coat/gem/belt/trim land well;
  face partly hair-obscured in geometry, honest label kept.
- Decimated 552,678 -> 120,000 faces, 2.4MB GLB (colour transferred
  nearest-vertex); TripoSR opt 40,000 faces 0.8MB alternate in repo.
- Embedded base64 offline: character panel + desktop pet (same panel.html)
  + preview.html; minimal GLB parser in vex.js, no loader dependency.
  Generated default, procedural fallback toggle (?model=procedural).
  Static mesh motion: hover/lean/tilt/mouse-turn/speaking bob, aura states;
  no fake lip-sync/blink on generated model.
- Screenshots: screenshots/gen-app-idle.png, gen-app-speaking.png,
  vex-generated-front.png, vex-generated-face.png, vex-triposr-front.png.
- Skills applied: threejs-webgl/fundamentals/animation/lighting/materials/
  geometry/loaders/performance, character-model/rigging/kit/animation-qa,
  3d-model-generation + 3d-asset-generation + image-to-3d (paid routes
  rejected, open-source Kaggle route used), forma (fallback parts),
  kaggle-research, github-release-assistant/management, rust/rust-review.
- Remaining: Hunyuan Paint texture finish on Kaggle (paint weights were
  deleted to free disk; shape kept) — swap in if it beats projection.
- Windows launch / pet / hotkey / voice on user PC: NOT TESTED.

## v2.2.1 — clarity pass (2026-12-21)
- User: preview/face not clearly visible, wants fully clear ultra 3D.
- Root cause: vertex colours double-darkened (mean 15/255). Fix:
  character/clarity.py gamma lift, graph de-mottle smoothing, de-purple,
  face-region lift, red-accent pop. Mean colour 15 -> 34/255, screenshot-proven.
- Bright studio: hemisphere light, key 3.0, white fill, ACES 1.24,
  env 0.75, lighter backdrop, larger stage (520x660) + closer camera,
  anisotropy 8, glowing red eyes on generated head.
- Tried and rejected with screenshots: stronger gamma (washed white/pink),
  full concept re-projection (sampled grey background, worse).
- Honest limit: face geometry hair-obscured/melted close-up. True clear
  face = new hair-back concept + Kaggle shape regen (~1-2h) and/or Hunyuan
  Paint texture finish (rerun in progress separately; swap path ready:
  replace character/generated/vex-generated.glb, rerun build-single.py).
- Skills: threejs-lighting, threejs-materials, threejs-textures,
  better-colors, character-model, image-enhancer.
- Windows launch NOT TESTED.

## v2.2.2 — Hunyuan Paint textured Vex (2026-12-21)
- Kaggle Paint finished: 1,919 s, peak VRAM 10.4 GB GPU1.
  vex-hunyuan-textured.glb 18,815,540 B, 552,678 faces, 2048x2048
  baseColorTexture, sha256 f7f6586a... (report-textured.json).
- Decimated preserving UVs (character/decimate-textured.mjs,
  gltf-transform weld+simplify meshoptimizer, ratio 0.217, lockBorder):
  119,930 faces, 127,701 verts, texture 2048 JPEG q88, 4.35 MB GLB
  (1024 variant was 4.13 MB; 2048 kept for clarity). Embedded base64
  panel+pet+preview offline (~6.65 MB html each).
- vex.js parser: embedded texture support (sRGB, flipY=false,
  anisotropy 8) + interleaved-attribute deinterleave (byteStride);
  vertex-colour fallback kept. v2.2.1 bright presentation/eyes kept.
- Screenshot verdict (same CPU software renderer both models; headless
  Chromium screenshot timed out under swiftshader in this VM):
  screenshots/gen-textured-front.png + gen-textured-face.png vs
  projection renders. Textured clearly better: clean dark coat, red
  trim/lining, gem, belt, pants, boots, no mottling. Face still
  hair-obscured with pale patch — cleaner, not photoreal-clear.
  Kaggle axis-wrong sampling previews ignored for orientation.
- Skills: threejs-textures, threejs-loaders, threejs-lighting/materials,
  character-model, 3d-model-generation/3d-asset-generation (paid routes
  rejected), github-release-assistant/management, rust/rust-review.
- License warning stands: Tencent Community License, commercial OK
  outside EU/UK/South Korea (India OK), >1M MAU separate license.
- Windows launch / pet / hotkey / voice on user PC: NOT TESTED.

## v2.3.0 — clear-face Vex (2026-12-21)
- New concept hair tied back, face fully visible
  (kaggle-vex/reference/concept-clearface.png). Hunyuan3D-2 shape 211 s
  GPU0 + Paint 1,464 s GPU1, Kaggle 2xT4 sequential.
  vex-clearface-textured.glb 20,723,872 B, 603,724 faces, 476,716 verts,
  2048x2048 texture.
- Decimated preserving UVs (decimate-textured.mjs ratio 0.199):
  120,140 faces, 128,600 verts, texture 2048 JPEG q88, 4.49 MB GLB.
  Embedded panel+pet+preview offline (~6.84 MB html); panel GLB byte-equal
  verified. v2.2.2 GLB kept as vex-textured-v222.glb.
- Camera pulled back (z 3.32) so boots fit; old glowing-eye overlay
  removed (texture eyes visible). Face close-up camera lowered.
- Screenshot verdict (headless Chromium swiftshader, preview.html):
  screenshots/gen-clearface-front.png + gen-clearface-face.png. Face
  CLEARLY better than v2.2.2: hair back, both eyes/nose/mouth/ears/horns
  readable, no hair over face, no pale patch. Honest limit: head tilts
  down in generated geometry, eyes are dark sockets, close-up stylized
  not photoreal; static/unrigged, no lip-sync/blink on generated model.
- Skills: threejs-textures, threejs-loaders, threejs-lighting/materials,
  character-model, 3d-model-generation/3d-asset-generation (paid routes
  rejected), github-release-assistant/management, rust/rust-review.
- License warning stands: Tencent Community License, commercial OK
  outside EU/UK/South Korea (India OK), >1M MAU separate license.
- Windows launch / pet / hotkey / voice on user PC: NOT TESTED.

## v8.0.0 — Obscura headless browser engine (2026-12-26)
- Engine option auto/obscura/chrome in Settings; Obscura via MCP stdio
  (stateful tabs/cookies/click/fill, local pipe, no port) — chosen over
  CDP serve. Tools: navigate/snapshot/markdown/links/click/fill/type/
  evaluate/screenshot/PDF/cookies/tabs/scroll/key/nav, approvals +
  sandbox + password/card/OTP refusal on both engines, Chrome fallback
  announced in chat/log.
- One-click download v0.2.9 Windows zip 72,908,826 B, SHA256 pinned
  3f0b77…54e9 verified before traversal-safe unzip (exe+worker+DLLs
  together in app-data/obscura). Auto-detect user path/beside exe/
  app-data/PATH, version shown, stealth + proxy, Test = real fetch+timing.
- Honest limits: light pages 1-4s verified; YouTube ~30s partial,
  Wikipedia screenshot 42s — not oversold, fallback stays.
- Skills: browser-automation, browser-use, ghost-qa, agency-desktop-app-
  engineer, design-system, securing-agentic-ai-tool-invocation,
  agent-sandbox, tool-design, github-release-assistant/management,
  rust/rust-review.
- CI minimal: push/PR CI disabled (manual only), single tag Release run
  (test+build) to protect Actions minutes (196 left till 2027-01-01).
- Windows launch NOT TESTED.
- Redesign merged same v8: Theme global tokens, advanced options,
  animations, i18n EN/HI/KN/PT, TS/JS orb + HTML/CSS preview, optional
  Python plugin bridge. Skills added: ui-design-system, antigravity-
  design-expert, framer-motion, motion-designer, i18n-localization,
  agency-internationalization-engineer, python-project-structure.
