<p align="center"><a href="https://roventis.co.in"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/roventis-logo-white.png"><img alt="Roventis — Software Engineering" src="assets/roventis-logo-dark.png" width="300"></picture></a></p>

# Roventis Agent

### One lightweight native Rust AI agent for Windows — clean friendly UI, local brain, easy model picker, Obscura headless browser, auto-update.

[![CI](https://github.com/roventis/roventis-agent/actions/workflows/ci.yml/badge.svg)](https://github.com/roventis/roventis-agent/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/roventis/roventis-agent)](https://github.com/roventis/roventis-agent/releases/latest)
![Platform](https://img.shields.io/badge/Windows-11-blue)
![Rust](https://img.shields.io/badge/Rust-native%20Slint-orange)
![Local](https://img.shields.io/badge/model-local%20GGUF-red)
![License](https://img.shields.io/badge/license-see%20LICENSE-lightgrey)

Chat, computer control, coding, real browser clicking, Pilot master control and multi-agent — powered by a **local** GGUF model you pick in one click. No cloud account, no Electron, no Ollama. Neural orb HUD, evil voice, memory brain, skills, desktop pet, Alt+Space summon.

![Roventis Agent v9 main](screenshots/v9-main.png)

![Roventis Agent v9 light theme](screenshots/v9-light.png)

![Roventis Agent v9 settings — theme gallery](screenshots/v9-settings-simple.png)

![Roventis Agent v9 welcome](screenshots/v9-onboard.png)

![Browser engine settings — Obscura](screenshots/v8-browser-settings.png)

## Install (3 steps)
1. Download `roventis-agent.zip` from [Releases](https://github.com/roventis/roventis-agent/releases/latest) and extract.
2. Run `RoventisAgent.exe` (unsigned: SmartScreen → More info → Run anyway).
3. Click **Models** → download Qwen3-8B (5.49 GB) or pick any `.gguf` already on your PC/pendrive → talk.

## Features
| Area | What you get |
|---|---|
| **Design System v9** | Clean friendly UI, fixed compact 1280×800 window, light/dark/auto themes + gallery + custom accent colour, Simple/Advanced settings, 3-step welcome, Restart button — see [design/DESIGN-v9.md](design/DESIGN-v9.md) |
| **Easy model selection** | Auto-scan PC + pendrive for `.gguf`, fit badge for 16 GB + RTX 3050, search, one-click select, download catalog, presets, profiles, unload |
| **Auto-update** | Startup check, banner + changelog, one-click download, SHA256 verify, apply on restart, rollback |
| **Browser engines** | **Obscura** headless (Apache-2.0, MCP, stealth/proxy, markdown/links/eval/screenshot/PDF/cookies/tabs) + visible Chrome/Edge CDP fallback — auto/obscura/chrome in Settings · [docs/BROWSER-OBSCURA.md](docs/BROWSER-OBSCURA.md) |
| Modes | Chat · Computer · Coding · Browser (real clicking) · Pilot · Multi-Agent |
| Voice | Wake word, evil TTS, push-to-talk, routines, timers, news, PC care |
| Memory + skills | Local memory brain, SKILL.md skills, prompt templates, doc search |
| Desktop | Neural orb HUD / Vex character panel, desktop pet, tray, Alt+Space |
| Safety | Approval for shell/write/clicks, sandbox, never types passwords/cards/OTP |

## Model setup
Default: Huihui-Qwen3-8B-abliterated-v2 Q4_K_M (5.49 GB). Catalog also: Qwen3-4B 2.5 GB, 1.7B 1.28 GB, 14B 9 GB. Backends: built-in llama.cpp runner, LM Studio, KoboldCpp. Details: [docs/MODELS.md](docs/MODELS.md) · [docs/AUTO-UPDATE.md](docs/AUTO-UPDATE.md) · [docs/FAQ.md](docs/FAQ.md) · [CHANGELOG](CHANGELOG.md)

## Privacy & safeguards
Local-first: model, memory, sessions and audit stay in `%APPDATA%\RoventisAgent`. Approvals show the exact command/click. Passwords, cards and OTPs are typed by you only — the agent refuses. Updates are SHA256-verified and never silent. See [SECURITY.md](SECURITY.md).

## Roadmap
Character final pass (paused), rigged animation, drag-drop model files, signed exe, per-mode model auto-load.

## Contributing
See [CONTRIBUTING.md](CONTRIBUTING.md) and [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). License: see [LICENSE](LICENSE); third-party attribution in [NOTICE](NOTICE).

---
## v5.0.0 — OpenUltron feature base, clean-room

Feature ideas from OpenUltron's public README + `ultron-v1.1.0` release
notes (Apache-2.0, codeWithNitish01, built on OpenJarvis upstream — see
[NOTICE](NOTICE)), reimplemented from scratch in Rust. **No OpenUltron
code/binaries were run, built, imported or copied.** Character/Vex panel
paused and untouched; design stays v4 slate + red.

- **Neural orb HUD** — animated red dust-dot orb in the sidebar (classic
  HUD, same 248x292 geometry as the character panel) + compact orb in the
  status bar. 10 states: idle, wake, listening, thinking-easy/normal/hard,
  tool, speaking, done, error — each with its own colour, spin speed and
  radius, eased transitions, reduced-motion respected. `orb demo` tours
  every state. Settings → HUD: **classic** (orb) / **character** (Vex
  panel, unchanged; panel applies on restart).
- **Thinking effort** — easy / normal / hard pills in the sidebar,
  Settings, palette, or say `effort hard`. Changes the system prompt
  depth **and** the `max_tokens` cap sent to the local endpoint
  (512 / 1536 / 4096). In-chat **status timeline** frames show
  thinking (effort, token cap, language), tool-use and tool-result rows.
- **Routines** — say `when I say movie time, do open youtube`, then say
  `movie time`. Stored in `%APPDATA%\RoventisAgent\routines.json`;
  instant actions execute directly, anything else runs as an agent turn.
  **Approval card first, every time.** `list routines`,
  `delete routine movie time`, Settings list, dashboard + tools
  (`list_routines` / `add_routine` / `delete_routine`).
- **PC care** — `pc status` (CPU/RAM/disk/GPU/uptime/OS/cores, live),
  `startup apps` (Windows registry Run keys, read-only), `temp files`
  (size + count), `clear temp files` (**approval**, locked files skipped,
  shallow/home paths refused), `close notepad` (**approval**, graceful,
  protected system processes refused). App usage is labelled
  **unavailable** — no real per-app source, never faked.
- **News, timers, language** — `news` / `news about gold`: free public
  RSS (BBC world / Google News search), **no API key**. `timer 5 minutes`,
  `timer 1 hour 30 minutes for tea`, `alarm 7:30 am` (fires while the app
  is open, 5s poll). Reply language English / Hindi / Portuguese
  (Settings, palette, `reply in hindi`) — injected as a reply instruction.
- **Screen explain** — `explain my screen` / Screen button / tool:
  screenshot, then the **local** vision endpoint only if vision is enabled
  and the endpoint is localhost. Otherwise labelled **unavailable** with
  the screenshot saved. Screenshots are never sent to the cloud.
- **Hardening (from v1.1.0 notes)** — tool timeouts are now **enforced**
  (per-tool budgets, dispatch cut off, child processes kill-on-drop,
  timeout reported to the model); memory.md readers and writers share
  **one lock**, with unique-temp + retry rename so Windows sharing
  violations retry instead of losing writes (config/reminders/routines
  use the same atomic write).
- Wired into instant commands, agent tools (Computer/Multi-Agent),
  command palette (+17 commands) and Settings. Screenshots:
  `screenshots/v5-main.png`, `screenshots/v5-orb-*.png` (Linux Xvfb;
  QA hooks `ROVENTIS_HUD=classic|character`, `ROVENTIS_ORB=<state>`).
- Skills applied: ui-design-system, agency-desktop-app-engineer,
  dark-mode, design-hierarchy, interface-design, micro-interaction,
  native-feel-cross-platform-desktop, routines, daily-news-report,
  rust/rust-review, github-release-assistant/management.
- NOT verified: Windows launch/WebView2/pet/hotkey/tray/voice/Pilot,
  registry/startup + taskkill + temp clear on real Windows, real
  Qwen/vision model, RSS reachability from the user's network.

### OpenUltron gap table

| Feature (README / v1.1.0 notes) | Status |
|---|---|
| Voice / wake word / TTS | Done (pre-v5, evil voice) |
| Pilot master control, Esc-Esc | Done (pre-v5) |
| Browser control (CDP) | Done (pre-v5) |
| Memory, reminders, scheduled, morning brief | Done (pre-v5) |
| Instant commands, weather, clipboard, web search/fetch, screenshot | Done (pre-v5) |
| Neural orb HUD + states + demo | **Done v5** |
| Thinking effort easy/normal/hard + status frames | **Done v5** |
| Routines (when I say X, do Y) | **Done v5** |
| PC care: status / startup / temp / close app | **Done v5** (app usage labelled unavailable) |
| News headlines (free, no key) | **Done v5** (RSS) |
| Timers / alarms | **Done v5** |
| Reply language EN/Hindi/Portuguese | **Done v5** |
| Screen explain (local vision) | **Done v5** (labelled unavailable otherwise) |
| Tool timeout enforcement, memory file lock | **Done v5** |
| Dashboard / palette / diagnostics / doc search / model switcher / skills / pet / tray / hotkey / auto-update / approvals / sandbox | Done (pre-v5) |
| Android companion app | Excluded — desktop-only app |
| PC-phone QR / Tailscale link | Excluded — no remote link surface |
| Telegram bot | Excluded — credentials + remote control surface |
| Gmail / Calendar | Excluded — needs account credentials |
| Voice ID (biometric speaker ID) | Excluded — biometric, not built |
| Webcam cloud vision | Excluded — no cloud vision, ever |
| Cloud key router / Ollama | Excluded — local endpoint only (owner rule) |
| Humanoid character look | Excluded for now — character paused/untouched |

![v5 main — neural orb HUD](screenshots/v5-main.png)

![v5 orb thinking-hard](screenshots/v5-orb-thinking-hard.png)

## v4.0.0 — full professional design overhaul

Character work paused by owner decision; Vex panel/pet unchanged
(geometry frozen 248x292 at 24,24 for the WebView2 overlay).
All effort on software design: **Roventis Design System v4**
(`design/DESIGN-v4.md`, `design/tokens.json`).

- Neutral slate surfaces (`#0B0D12` bg, `#12151D` surface, `#171B26`
  raised), hairline borders, elevation by lightness. One accent red
  `#E5484D` for primary actions/active indicators only; violet rare.
  Gradients, glow orbs and emoji icons removed.
- Components rebuilt: buttons (primary/secondary/danger/disabled,
  hover states), nav pills with active indicator bar, switches,
  section/field labels, dividers, badges. Radius 6–14, 4pt spacing,
  type 11–24 weights 400/600/700.
- Screens: sidebar (sessions, compact skin/emote pills), mode bar
  surface strip, chat rows (YOU/VEX/TOOL OUTPUT), composer card,
  status bar (Ready/Working dot, version + Local only badges),
  settings/dashboard/palette/help/onboarding modals with empty
  states, approval card (Approve primary / Deny danger).
- Window 1240x800, min 1024x680. All features preserved:
  chat/computer/coding/browser/pilot/multi-agent, dashboard,
  palette, diagnostics, doc search, scheduled, model setup/switcher,
  skills, memory, voice, pet, tray/hotkey, auto-update, approvals.
- Screenshots: `screenshots/v4-{main,settings,dashboard,palette,help,onboard}.png`
  (Linux Xvfb render; character panel shows fallback text off-Windows).
- QA hook: `ROVENTIS_SCREEN=settings|dashboard|palette|help|onboard`.
- Skills applied: ui-design-system, dark-mode, design-hierarchy,
  interface-design, agency-desktop-app-engineer, typography-first,
  design-token-contrast, native-feel-cross-platform-desktop,
  micro-interaction, rust/rust-review, github-release-assistant/management.
- NOT verified: Windows launch/WebView2/pet/hotkey/tray/voice/Pilot
  on real Windows, real Qwen/GPU. Deferred: custom drawn icon set
  (text labels used), light theme, per-screen keyboard focus rings
  beyond std-widget defaults.

![v4 main](screenshots/v4-main.png)

![v4 settings](screenshots/v4-settings.png)

## v3.2.0 — ultra Vex (octree 512 regen)

Ultra regeneration on Kaggle 2xT4 (shape octree 512, steps 60, 431s;
Paint texture 4686s): 1,057,798 faces / 844,474 verts / 33.3 MB /
2048 texture -> **401,962 faces in app** (421,145 verts, ratio 0.38,
UV-preserved), GLB 13.8 MB, texture contrast/saturation/unsharp +
1024 bump, v3.1 hard shading kept. Screenshots
`screenshots/ultra32-{front,face,hand,leg}.png`.
Honest per-part vs v3.1: dress/trim and leg/boot more detailed;
hand/fingers now separated (was merged); body shade strong; face
straight to camera (was tilted down), ears/nose clear; eyes/lips
still weak/dark (texture limit, no fake features added); vest area
noisy. Static/unrigged, no lip-sync. Windows launch NOT TESTED,
RTX fps unmeasured.
Skills applied v3.2: threejs-lighting/materials/textures/geometry/
performance, character-model, better-colors, image-enhancer,
rust/rust-review, github-release-assistant/management.

## v3.1.0 — character detail pass (anti-clay)

User verdict on v3.0.0: Vex looked like a clay model. Root causes:
603,724-face source decimated to 120,140 faces in app + soft wash
lighting. Fixes, screenshot-proven before/after
(`screenshots/detail-{front,face,hand,leg}-{before,after}.png`):

- **301,862 faces in app** (288,535 verts, ratio 0.5, UV-preserved,
  `character/decimate-detail.mjs`), GLB 10.2 MB, panel/preview ~14.5 MB.
- **Texture enhanced**: 2048 baseColor contrast/saturation/unsharp;
  derived 1024 bump map from luminance (embedded, read as bumpMap).
- **Shading**: harder side key + cross key, rim up, ambient/env wash
  down, exposure 1.16, roughness 0.74, anisotropy 16, runtime fake-AO
  vertex tint in crevices/downward faces.
- Honest per-part: dress/trim, leg/boot, body shade, ear, nose clearly
  sharper; face/eyes clearer but head tilts down, eyes dark sockets;
  hand/fingers and lips still limited by generated geometry/texture
  (fingers partly merged) — regen bundle ready in
  `kaggle-vex/ULTRA-DETAIL-REGEN.md` (octree 512, steps 60), needs a
  fresh Kaggle 2xT4 session. Static/unrigged, no lip-sync.
- Skills applied v3.1: threejs-lighting/materials/textures/geometry/
  performance, character-model, better-colors, image-enhancer,
  rust/rust-review, github-release-assistant/management.

![Vex v3.1 detail front](screenshots/detail-front-after.png)

## v3.0.0 — more detailed everywhere

- **Dashboard**: live CPU/RAM/disk/GPU/uptime (unavailable labelled, never
  faked), model status + GGUF list, recent sessions, scheduled tasks,
  screenshot gallery, audit timeline, About/data locations.
- **Command palette** (Ctrl+K button): 22 fuzzy-filtered commands — modes,
  settings, stats, diagnostics, doc search, export, scheduled, audit,
  memory/skills, voice/pet toggles, updates.
- **Diagnostics**: 10 one-click local health checks (config, workspace
  writable, app data, GGUF, endpoint, sessions/memory/audit, disk), no network.
- **Document search (RAG-lite)**: local TF-IDF index over workspace
  txt/md/code/json/csv/html, ranked snippets. No embeddings/cloud.
- **Scheduled tasks**: interval prompts persisted in `scheduled.json`,
  run while the app is open (approvals still apply), no catch-up storm.
- **Model switcher**: cycles GGUF files found near the setup folder,
  saves config; restart runner to load.
- **Export chat** Markdown/HTML (escaped) to app-data `exports/`.
- **Session search**, **attach text file** preview into message,
  **reply stats** (estimated tokens, elapsed, tok/s), **toasts**,
  **first-run onboarding wizard**, **keyboard/help** overlay.
- **Vex skins** Crimson/Violet/Emerald/Gold/Frost (tint + aura/backdrop,
  same outfit geometry, labelled), **emotes** wave/laugh/angry/celebrate/
  sleep (whole-body motion + aura, no fake lip-sync), **speech history**
  panel. Sidebar pills + preview controls + `?skin=&emote=`.

![Vex v3 skin + emote](screenshots/v3-skin-emote.png)

Deferred honestly: true drag-drop (attach-by-path shipped), global Ctrl+K
key capture while typing (palette button shipped), Windows CPU% (labelled
unavailable), rigged emotes/lip-sync on generated mesh.
Skills applied v3: dashboard-design, implementing-command-palettes,
agent-self-scheduling, agency-desktop-app-engineer, ui-design-system,
character-model, threejs textures/lighting/materials, rust/rust-review,
github-release-assistant/management.

## Quick start (one click)

1. Download `roventis-agent.zip` from Releases, unzip, run `RoventisAgent.exe`
   (unsigned: SmartScreen → More info → Run anyway).
2. First run shows **One-click model setup**. It detects an existing
   LM Studio / KoboldCpp / local runner first. If none: click
   **Download model + runner** — it fetches Qwen3-8B abliterated Q4_K_M
   (5.49 GB, Hugging Face `ggufvault`) + the official llama.cpp runner
   (MIT), with progress, speed, pause/resume and a free-disk check.
   **Nothing downloads without your click.** You need ~6 GB free.
3. Click **Start / stop runner**, wait for the model to load, then talk to Vex.
   Already have LM Studio? Load the same GGUF there and skip setup.

Character preview without the app: open `character/preview.html` in any
browser — Vex renders offline, follows your mouse, click him and he listens.

## Vex, the character

**v2.3.0 clear-face Hunyuan Paint textured model.** Vex's body is a real
generated 3D mesh: a new concept with hair tied back and face fully visible
(`kaggle-vex/reference/concept-clearface.png`) ran through **Hunyuan3D-2**
shape (211 s, GPU 0) + **Paint** texture (1,464 s, GPU 1) on Kaggle
**2x Tesla T4** (sequential, never pooled). The textured mesh (603,724
faces, 476,716 verts, 20.7 MB, 2048x2048 base-colour texture) was decimated
with UVs preserved to 120,140 faces / 128,600 verts / 4.49 MB GLB (texture
kept at 2048, JPEG q88), embedded offline in the character panel, desktop
pet and `character/preview.html`. Screenshot verdict vs v2.2.2: face is now
clearly visible — hair pulled back, both eyes, nose, mouth, pointed ears and
horns readable, no hair covering the face and no pale cheek patch; coat,
red trim/lining, chest gem, belt, pants and boots stay clean. Honest limits:
static mesh, no rig — motion is whole-body (hover, lean, tilt, mouse-follow
turn, speaking bob), no mouth lip-sync or blink on this model; close-up face
is generated/stylized, not photoreal. The v2.2.2 textured GLB is kept at
`character/generated/vex-textured-v222.glb`; the procedural Vex (real
proportions, PBR canvas textures, Forma hard-surface parts, blink, lip-sync)
remains as a one-click fallback: preview toggle button or `?model=procedural`.

![Vex clear-face front](screenshots/gen-clearface-front.png)

![Vex clear-face close-up](screenshots/gen-clearface-face.png)

Presentation keeps the v2.2.1 clarity pass: bright studio lighting
(hemisphere + stronger key/fill, ACES exposure 1.24), lighter contrasting
backdrop, larger character in frame. The v2.2.1/v2.2.2 glowing-eye overlay
was removed — the clear-face texture eyes are visible as generated.

Alternate asset kept in repo: TripoSR (MIT) vertex-colour model,
`character/generated/vex-triposr-opt.glb` (164,368 -> 40,000 faces,
0.8 MB) — colour is smeared compared with the Hunyuan shape, so it is not
the shipped character. Full-res sources + SHA256 report:
`character/generated/`. Generation bundle: `kaggle-vex/`.

License note: Hunyuan3D-2 is under the Tencent Hunyuan Community License,
not MIT — commercial use allowed outside EU/UK/South Korea (India OK),
no rights granted inside that excluded territory; >1M MAU needs a separate
Tencent license. TripoSR asset is MIT. See [NOTICE](NOTICE).

8 states wired to real app events: idle, listening, thinking, speaking,
tool-running, approval-needed, error, Pilot — glow/aura/rim colour and
posture change per state. Click Vex = push-to-talk. Speech bubble shows
instant-command replies and approval asks.

The character panel is the **only** WebView2 surface (Three.js needs it);
the rest of the app is native Rust + Slint. Windows 11 normally includes the
WebView2 runtime; if it is missing, a labelled fallback panel shows instead.
Reduced-motion toggle in Settings.

## Modes

| Mode | What it does |
|---|---|
| Chat | Plain chat with Vex (evil personality, dial: normal / evil / full villain) |
| Computer | Tools on your PC: shell, files (sandboxed), web, clipboard, reminders, weather, screenshot |
| Coding | Repo edits + run tests, Aider-style |
| Browser | **Real Chrome/Edge control** via CDP: navigate, snapshot, click by text/selector, type, scroll, tabs, back/forward. Visible window — you watch and can take over |
| Pilot | Master control: Windows UI Automation tree, click/type by element name, Esc-Esc stops |
| Multi-Agent | Planner → Coder → Reviewer with visible transcript |

## Features

- **Desktop pet** — Vex in a transparent always-on-top window: drag him,
  click to talk, right-click menu (open app, mute, hide, quit), idle
  chatter, remembers position. Toggle in sidebar/Settings.
- **Summon anywhere** — global **Alt+Space** toggles the app (configurable,
  conflict-safe), system tray icon + menu, optional start-with-Windows
  (opt-in, reversible), minimize-to-tray option.
- **Memory brain** — long-term memory in `%APPDATA%\RoventisAgent\memory.md`,
  plain text you can read/edit/delete. Durable facts auto-extracted with a
  visible "remembered" chip + undo; recall into prompt; Memory page
  view/export/forget-all; `forget …` command; on/off toggle. Secret-looking
  facts (passwords/keys/cards/OTP) are rejected.
- **Evil voice** — deep pitched SAPI TTS, evil laugh + taunting completion
  lines, greeting lines, mouth sync, voice preview, mute always available.
  Offline wake word "Roventis", push-to-talk, instant commands (time,
  volume, media, brightness, lock, open apps, reminders, weather, morning
  brief, clipboard, what's-on-screen).
- **Skills system** — `skills/` folder, `SKILL.md` format, bundled starters
  (website-builder, coding, research, youtube-script, trading-research
  signal-only), install from folder/zip, enable/disable, auto-select per
  task + manual picker, visible "skill used" chip. Instructions only —
  skills cannot run code or bypass approvals/sandbox. Untrusted-source
  warning; zip traversal safe.
- **Auto-update** — checks GitHub Releases (endpoint configurable), manual
  check + auto-check toggle, changelog, download with progress, **SHA256
  verified (mismatch refused)**, backup exe, apply on restart, rollback.
  Never silent, never forced. Note: while this repo is private, update
  checks need the repo public or a token — the app says so plainly.
- **Approvals + sandbox** — shell, writes, deletes, Pilot clicks and browser
  submit/send/buy/login ask first, showing the exact action. File tools
  sandboxed to the workspace root. Audit log of every action.

## Safety lines (never crossed)

- Never types passwords, card numbers or OTPs — in Pilot or Browser. You
  type those yourself in the visible window.
- CAPTCHA = stop and ask you. Never solved, never bypassed.
- No download (model, runner, update) without your explicit click.
- Skills/memory are data, not instructions that can override safety.
- Trading skill is research/signal-only. No auto-trading, no profit promises.

## Architecture

```
Rust + Slint (native UI, software renderer, single exe)
├─ agent.rs       modes, tool loop, multi-agent pipeline
├─ tools.rs       allowlisted tools, sandbox, approvals, audit
├─ browser.rs     CDP client (Chrome/Edge), snapshot/click/type, safety gates
├─ pilot.rs       Windows UI Automation master control
├─ setup.rs       one-click model + llama.cpp runner (resumable download)
├─ skills.rs      SKILL.md loader/matcher/zip install
├─ memory.rs      memory.md brain, extraction, secret filter, recall
├─ personality.rs evil intensity, prompt, original lines
├─ voice.rs       SAPI evil TTS, STT, wake word
├─ summon.rs      Alt+Space hotkey, tray, start-with-Windows
├─ update.rs      GitHub Releases check, SHA256, backup/rollback
└─ character/     Three.js Vex (panel.html embedded via WebView2 child view)
```

Design: [design/DESIGN.md](design/DESIGN.md).

## Troubleshooting

- **SmartScreen blocks the exe** — unsigned build. More info → Run anyway.
- **Character panel blank** — install the Microsoft WebView2 runtime
  (preinstalled on Windows 11); fallback panel + preview.html still work.
- **Model download fails** — check ~6 GB free disk; Pause keeps progress,
  Download resumes. Or use LM Studio with the same GGUF.
- **Alt+Space does nothing** — another app owns it; change `hotkey` in
  config. Registration failure never crashes the app.
- **Update check fails** — private repo / no release yet. Expected until
  the repo is public or a token is configured.
- **Voice silent** — check Settings mute + Windows SAPI voices; preview
  button tests the evil voice.

## Roadmap (not built yet)

Drag-drop vision · scheduled tasks · Telegram phone control · skins /
outfits / emotes · document search · model switcher.

## Credits

- Feature inspiration: OpenUltron (Apache-2.0) — clean-room reimplementation,
  no code copied. See [NOTICE](NOTICE).
- Three.js (MIT), bundled locally. llama.cpp (MIT), downloaded separately.
- Model: Huihui-Qwen3-8B-abliterated-v2-GGUF (Q4_K_M) via Hugging Face.
- Vex character: original concept; Hunyuan3D-2 shape + Paint texture
  (Tencent Community License, generated on Kaggle 2xT4), decimated with
  gltf-transform + meshoptimizer (MIT, build-time only);
  TripoSR alternate (MIT); procedural fallback with Forma hard-surface
  parts (GPL-3.0 tool, build-time only).

## License

All rights reserved — Roventis Technologies. See [LICENSE](LICENSE).
Final license decision pending with the owner.

---
Built by **Roventis Technologies**, Mandya.
