# Architecture & languages — honest map

| Layer | Language | Where |
|---|---|---|
| Core agent, tools, browser engines, model picker, update | **Rust** | `src/*.rs` |
| Native UI | Slint (Rust) | `src/main.rs` |
| Orb/character panel (Windows WebView2 child view only) | **JS** (Three.js) | `character/panel.html`, `character/vex.js` |
| Orb preview surface | **TypeScript** + compiled JS mirror | `web/orb.ts`, `web/orb.js` |
| Preview pages | **HTML/CSS** | `character/preview.html` |
| Optional user plugins | **Python** (only if user has it, never required/bundled) | `workspace/plugins/*.py`, `src/plugins.rs`, `python_plugin` tool with approval+timeout+sandbox cwd |
| Headless browser engine | Rust binary by Obscura project (Apache-2.0, user-downloaded) | MCP stdio, `src/obscura.rs` |

No Electron, no localhost-as-product, no bundled Python/Node runtime.
The shipped exe is one native Rust binary; JS/TS/HTML are panel/preview
surfaces, Python is an optional bridge that stays off without Python.
