# Changelog

## v9.0.0 — Clean friendly redesign + fixed compact window + Restart
- **Fixed size**: window locked 1280×800 (min=max), content fits, every screen screenshot-audited at 1280×800, modals inside.
- **Themes**: daylight light theme, midnight/graphite/abyss/ember, auto (follows OS), theme gallery preview cards, accent swatches + custom `#RRGGBB` colour. All themes AA contrast-tested.
- **Clean/friendly**: character options collapsible in sidebar, plain-language labels, bigger targets, 3-step welcome, Settings Simple/Advanced tabs, plain errors with a Fix step, subtle gradient-mesh backdrop.
- **Restart button**: status bar + Settings; confirms when Vex is working; chats/settings kept. Separate Restart model runner.
- All features/safeguards/Obscura/models/auto-update preserved. Windows launch NOT TESTED.

## v8.0.0 — Whole-software redesign + Obscura headless browser engine
- **Design System v8** ([design/DESIGN-v8.md](design/DESIGN-v8.md)): theme variants midnight/graphite/abyss/ember, accents crimson/violet/emerald/gold/frost, density, font size, sidebar collapse, orb style classic/rings/minimal, performance mode — advanced options at top of Settings, apply live, persist on Save.
- **Animations everywhere**: modal fade+rise, toast slide-in, sidebar width, orb physics/state easing, hover/pressed, progress, typing — opacity/transform only, speed off/reduced/normal/lively, reduced-motion always wins.
- **Languages**: Rust core + Slint UI, JS/TS orb panel/preview (`web/orb.ts`), HTML/CSS previews, optional Python plugin bridge (`workspace/plugins`, approval+timeout, off without Python). UI labels EN/Hindi/Kannada/Portuguese. No Electron/bloat — [docs/ARCHITECTURE-LANGUAGES.md](docs/ARCHITECTURE-LANGUAGES.md).
- **Obscura engine** (below).
- **Engine option** beside visible Chrome/Edge CDP: Settings → Browser engine `auto` (Obscura first, Chrome fallback, fallback shown in chat) / `obscura` / `chrome`.
- **One-click download** Obscura v0.2.9 Windows build (`obscura-x86_64-windows.zip`, 69.5 MB, exe+worker+DLLs together), SHA256 pinned + verified, traversal-safe unzip to app-data; auto-detect beside exe / app-data / PATH / user path; version + status shown.
- **Wired over MCP stdio** (not CDP): stateful tabs/cookies/click/fill, 38 typed tools, local pipe only. Agent tools: navigate, snapshot, markdown, links, click, fill/type, evaluate, screenshot, PDF, cookies, tabs, scroll, key, back/forward/reload — approvals/sandbox unchanged, password/card/OTP never typed on either engine.
- **UI**: engine selector, binary status/version, download/update, stealth toggle, proxy field, Test engine (real example.com fetch + timing).
- **Honest limits**: verified fast on light pages (1–4s); heavy pages can be slow/partial (YouTube ~30s partial, Wikipedia screenshot 42s in testing) — Chrome fallback stays.
- Apache-2.0 attribution in NOTICE/README/About. Auto-update preserved. CI trimmed to protect Actions minutes (release run only).

## v7.0.0 — Million-dollar UI/design
- **Design System v7** ([design/DESIGN-v7.md](design/DESIGN-v7.md)): deeper slate tokens, concentric radius 8–16, soft elevation shadows, refined type scale, WCAG AA contrast measured (text 18.1:1, muted 8.5:1, faint 5.2:1).
- **Custom icon set**: 34 stroke glyphs drawn as Slint Paths (modes, models, dashboard, commands, send/mic/attach, approval shield…), icon+label buttons, no emoji.
- **Brand**: Roventis logo mark in sidebar/onboarding/messages/pet, window + exe icon (`assets/icon.ico` embedded on Windows).
- **Every screen polished**: main/chat (avatars, inset user bubbles, typing dots), empty state with orb + suggestion cards, models, dashboard, settings, palette, help, onboarding, update banner, approval, toast — one ModalHeader pattern, hover/pressed states, reduced-motion respected.
- All v6 features/safeguards preserved: model picker, auto-update + rollback, approvals, sandbox.

## v6.0.0 — Easy model selection + auto-update + professional repo
- **Models picker**: auto-scan Downloads/Documents/LM Studio/app/pendrive for `.gguf`, size/quant/params/context/fit badge (16 GB + RTX 3050), search, one-click select, add file/folder path, favourites, recent, profiles, load presets (precise/balanced/creative), GPU layers/context/threads runner args, unload/free RAM, test model.
- **Download catalog**: Qwen3-8B abliterated 5.49 GB (default), 4B 2.5 GB, 1.7B 1.28 GB, 14B 9 GB — sizes + license, explicit click, resumable setup flow.
- **Advanced**: context usage meter, prompt templates, conversation branching helper, per-mode model assignment, settings+profiles export (secrets stripped) / import validation, perf overlay helper, palette + instant commands (`models`, `templates`, `export settings`).
- **Auto-update obvious**: on by default (toggle in Settings), startup check, update banner with version + changelog line, one-click Download + apply, progress MB, SHA256 verify (refuses unverifiable), staged apply on restart, backup + Rollback button, manual Check, last-checked time. Repo is public — works for everyone, no token.
- **Repo professional**: README hero/badges/feature table/install/FAQ, docs/, CONTRIBUTING, CODE_OF_CONDUCT, SECURITY, issue/PR templates, topics/description.

## v5.0.0 — OpenUltron feature base (clean-room)
Neural orb HUD (10 states), thinking effort, routines, PC care, news/timers/language, screen explain, hardening. No OpenUltron code copied/run; Apache-2.0 attribution in NOTICE.

## v4.0.0 — Professional design overhaul
Design System v4: slate surfaces, one red accent, all screens polished.

## v3.2.0 / v3.1.0 / v3.0.0 — Ultra character + detailed software
401,962-face Vex, dashboard, palette, diagnostics, doc search, scheduled tasks, skins/emotes.

## v2.x — Colour/textured/clear-face Vex, memory, evil voice, browser control, pet, tray/hotkey, auto-update core.
## v1.0.0 — First Rust + Slint release.
