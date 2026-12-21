# Roventis Agent — Vex

![CI](https://github.com/roventis/roventis-agent/actions/workflows/ci.yml/badge.svg)
![Rust](https://img.shields.io/badge/Rust-native-orange)
![Windows](https://img.shields.io/badge/Windows-11-blue)
![Local](https://img.shields.io/badge/model-local%20Qwen3--8B-red)

**One lightweight native Rust app** with a small evil anime demon inside.
**Vex** lives in the sidebar (real-time Three.js 3D), talks with a deep evil
voice, remembers you, haunts your desktop as a pet, and controls your PC —
chat, computer, coding, real browser clicking, Pilot master control and
multi-agent — powered by a **local** Qwen3-8B abliterated GGUF. No cloud,
no account, no Electron.

![Vex full body](screenshots/vex3-full.png)

![Vex face](screenshots/vex3-face.png)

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

Realistic-stylized evil demon (~6.5-head proportions: real torso, arms with
elbows/hands/fingers, legs with knees/boots, jaw/nose/lips/ears, detailed
red iris eyes, layered hair cards with fringe and long side locks, horns,
fangs, cape, red aura). Procedural Three.js geometry with canvas-generated
PBR diffuse/normal/roughness textures (skin pores, cloth weave/folds,
leather grain, hair strands), MeshPhysicalMaterial, ACES tone mapping, soft
shadows, environment + red rim light. Hard-surface parts (horns, pauldrons,
belt buckle, cape clasp, aura ring) modeled in **Forma** (GPL-3.0,
build-time only, not bundled) and embedded as geometry. No external model,
no copyrighted character. Honest label: procedural realistic-stylized, not
a scanned photoreal human. He floats, blinks, watches your mouse,
lip-syncs while speaking, and changes expression/glow for every real app
state: idle, listening, thinking, speaking, tool-running, approval-needed,
error, Pilot. Click Vex = push-to-talk. Speech bubble shows instant-command
replies and approval asks.

| Idle | Listening | Speaking | Pilot |
|---|---|---|---|
| ![idle](screenshots/vex-idle.png) | ![listening](screenshots/vex-listening.png) | ![speaking](screenshots/vex-speaking.png) | ![pilot](screenshots/vex-pilot.png) |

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
- Vex character: original design, procedural geometry + Forma hard-surface parts (GPL-3.0 tool, build-time only).

## License

All rights reserved — Roventis Technologies. See [LICENSE](LICENSE).
Final license decision pending with the owner.

---
Built by **Roventis Technologies**, Mandya.
