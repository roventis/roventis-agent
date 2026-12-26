# Browser engines — Obscura + Chrome

Roventis Agent has two browser engines (Settings → Browser engine):

| Engine | What | Best for |
|---|---|---|
| `auto` (default) | Obscura headless first, visible Chrome/Edge fallback | speed + safety net |
| `obscura` | Obscura headless first, Chrome fallback on failure | scraping/markdown/links |
| `chrome` | Visible Chrome/Edge via CDP only | login walls, CAPTCHA, watching |

Fallback is never silent: chat shows `[Obscura unavailable/failed: … — fell back to visible Chrome/Edge]`.

## Obscura
[Obscura](https://github.com/h4ckf0r0day/obscura) (Apache-2.0) is a Rust
headless browser. Roventis Agent does **not** bundle it. In Settings →
Browser: **Download Obscura** fetches the official v0.2.9 Windows build
(`obscura-x86_64-windows.zip`, 72,908,826 bytes, SHA256
`3f0b770e5eee4aa2f3de8c0fff871cab47f5ec3c315312f7659b420acc9554e9`,
verified before unzip; exe + worker + DLLs kept together in
`%APPDATA%\RoventisAgent\obscura`). Or place `obscura.exe` beside
`RoventisAgent.exe`, on PATH, or set a custom path. **Test engine** does a
real fetch of example.com and reports timing.

Wiring is **MCP over stdio**, not CDP: stateful session (tabs, cookies,
click/fill), 38 typed tools, local pipe only — nothing listens on a port.
Stealth fingerprint and proxy are Settings toggles/fields passed at launch.

Agent tools: `browser_open/snapshot/click/type/scroll/key/nav` (engine-routed)
plus `obscura_markdown/links/evaluate/screenshot/pdf/cookies/tabs/fill`.
Approvals and sandbox apply as before; evaluate + cookies always ask;
**passwords/cards/OTP are never typed on either engine**; CAPTCHA stops
and asks you to use visible Chrome.

## Honest limits (verified v0.2.9)
Fast on light pages: fetch/eval/markdown 1.1–1.7s, Hacker News JS render
193 links in 3.5s, 3 parallel URLs 2.2s, stealth UA + SSRF block pass.
Heavy pages can be slow or partial: YouTube ~30s partial (15 links),
Wikipedia screenshot 42s. That is why Chrome fallback stays.
