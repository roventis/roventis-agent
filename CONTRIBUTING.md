# Contributing

Roventis Agent by Roventis Technologies. Public repo, license in LICENSE.

## Build
```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```
Windows is the target; Linux builds for CI/screenshots (Xvfb + ROVENTIS_SCREEN hook).

## Rules
- Keep approvals/sandbox/password-card-OTP refusal intact.
- Local-first, no cloud dependency, no Ollama requirement, lightweight native Rust + Slint. WebView only for the character panel.
- UI changes need a screenshot. Features need tests. Update README/CHANGELOG/PROGRESS in the same PR.
- No fake/demo data presented as real; label unavailable honestly.
