# Architecture + trust boundaries (Cloudflare security-audit skill, Phase 1 recon)

Target: ~/workspace/roventis-agent (user-owned, local, non-destructive audit; no external probing).
Single Rust binary: Slint GUI → agent loop → {local LLM endpoint, tool layer, Pilot UIA, voice SAPI, instant commands}.
Data stays local: config/sessions/memory/reminders/audit.log in %APPDATA%/RoventisAgent.

Trust boundaries:
1. Model output = UNTRUSTED (local 8B, prompt-injectable via web/file content) → tool layer:
   allowlist per mode, approval for side effects, sandbox root, sensitive-action override, audit log.
2. Web content = UNTRUSTED → returned to model as tool result (injection source), SSRF guard on fetch.
3. LLM endpoint = user-configured local server; api_key only to that endpoint; plain-HTTP non-local key blocked.
4. Voice input = user speech, but wake-word false positives possible → instant commands limited to
   low-risk set; Pilot/shell still approval-gated.
5. Pilot UIA tree = other apps' UI text (untrusted names) → click/type by name approval-gated,
   secret-field refusal, Esc-Esc stop.
6. Filesystem: workspace root sandbox with canonicalization (symlink/.. defeat); shell cwd=root
   but shell itself is approval-gated because it can leave the sandbox — that is the boundary.
Assets: user's files, clipboard, screen, credentials typed in other apps, local network services.
