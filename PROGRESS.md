# Roventis Agent — Progress v2 (Vex)

- Percent: 94% (15/16; Figma v2 blocked)
- Stages done: 15/16 (Figma v2 blocked, counted not-done)
- Repo: https://github.com/roventis/roventis-agent (private)
- Figma: https://www.figma.com/design/aiwZHNdlz33SzlQ5MLabVx (v1 frames;
  v2 frames BLOCKED by Figma MCP Starter rate limit, exact error recorded)
- Tests: 80 passed, 1 ignored. CI GREEN all jobs:
  -D warnings clean, fmt clean (Linux). Windows CI is the real test.
- Windows launch on user PC / GPU / real Qwen / voice / Pilot / WebView2
  embed / pet / hotkey / tray: NOT VERIFIED on user PC yet.

Stages (16):
1. Design audit + v2 tokens — DONE (design/DESIGN.md, tokens.json, contrast measured)
2. Figma v2 frames — BLOCKED (MCP Starter rate limit; v1 frames untouched)
3. Three.js evil anime character Vex — DONE (procedural, 8 states, lip-sync,
   mouse-follow, blink, aura, preview.html offline, screenshots all states)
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
