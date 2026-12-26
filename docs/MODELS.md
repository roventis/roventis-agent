# Model selection (easy)
Click **Models** (top bar, red). The app auto-scans Downloads, Documents, LM Studio folders, app models folder, and removable/pendrive drives for `.gguf` files.
Each row: name · size · quant · params · context estimate · fit badge for 16 GB RAM + RTX 3050 (`fits` / `tight` / `too-big`). Click a row to select. Search filters by name/quant.
- **Add**: paste a `.gguf` path or a folder path (pendrive `E:\models` works).
- **Download catalog**: Qwen3-8B abliterated Q4_K_M 5.49 GB (default), Qwen3-4B 2.5 GB, Qwen3-1.7B 1.28 GB, Qwen3-14B 9 GB. Explicit click only, resumable, disk-checked.
- **Presets**: precise (temp 0.2) / balanced (0.7) / creative (1.0). GPU layers auto (99), context 8192 default, threads auto — applied when the llama.cpp runner restarts.
- **Profiles**: save model + preset, switch in one click. **Unload** frees RAM. Instant command: `models`.
