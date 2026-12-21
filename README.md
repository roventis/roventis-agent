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

![Vex generated model](screenshots/gen-app-idle.png)

![Vex Paint-textured front](screenshots/gen-textured-front.png)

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

**v2.2.2 Hunyuan Paint texture on the generated detailed model.** Vex's body is a real generated
3D mesh: **Hunyuan3D-2** shape + **Paint** texture generation ran on Kaggle
**2x Tesla T4** (sequential, never pooled; Paint 1,919 s, peak 10.4 GB on
GPU 1) from an original concept image. The textured mesh (552,678 faces,
18.8 MB, 2048x2048 base-colour texture) was decimated with UVs preserved
to 119,930 faces / 4.35 MB GLB (texture kept at 2048, JPEG), embedded
offline in the character panel, desktop pet and `character/preview.html`.
This replaces the v2.2.0/v2.2.1 concept colour projection, which was
mottled; Paint colours are clean (dark coat, red trim/lining, chest gem,
belt, boots — screenshot-proven front + face). Honest limits: static mesh, no rig —
motion is whole-body (hover, lean, tilt, mouse-follow turn, speaking bob),
no mouth lip-sync or blink on this model; the face is partly
hair-obscured in the generated geometry. The previous procedural Vex
(real proportions, PBR canvas textures, Forma hard-surface parts, blink,
lip-sync) remains as a one-click fallback: preview toggle button or
`?model=procedural`.

![Vex Paint-textured face](screenshots/gen-textured-face.png)

Presentation keeps the v2.2.1 clarity pass: bright studio lighting
(hemisphere + stronger key/fill, ACES exposure 1.24), lighter contrasting
backdrop, larger character in frame, glowing red eyes aligned to the
generated head. Honest limit: the face is still partly hair-obscured in
the generated geometry with a pale patch on one side — cleaner than the
projection version, not a clear photoreal face. A truly clear face needs
a new concept with hair pulled back + shape regeneration on Kaggle.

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
