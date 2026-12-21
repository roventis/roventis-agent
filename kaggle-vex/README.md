# Vex detailed 3D — Kaggle 2×T4 job (prepared, not yet run)

Goal: generate a very detailed, textured Vex GLB on Kaggle (2× Tesla T4,
15 GB each — **never pooled**; 31 GB RAM, ~20 GB disk, Python 3.13), then
integrate into Roventis Agent's Three.js character. No Blender, no MCP,
no paid APIs (₹0). Current procedural Vex stays as fallback.

## Tool research (verified 2026-12-21, GitHub + HF metadata)

| Tool | Input → output | VRAM (official) | License | Weights download | Verdict for T4 |
|---|---|---|---|---|---|
| **Hunyuan3D-2** (Tencent, 16,006★) | image → mesh + PBR texture (2048) | shape **6 GB**, shape+texture **16 GB total** | Tencent Community License (see below) | selective ≈16 GB (full repo 74.9 GB — must not clone weights) | **PRIMARY**, split stages |
| Hunyuan3D-2mini (0.6B) | image → shape | ~5 GB shape | same | 3.82 GB (fp16 safetensors) | shape fallback, less detail |
| Hunyuan3D-2.1 (3.0B) | image → shape+PBR | 10 GB shape, **29 GB** textured | same family | large | rejected: texture cannot fit |
| **TRELLIS** (Microsoft, 14,642★) | text/image → mesh/Gaussian, GLB texture 1024 | **≥16 GB necessary**, verified A100/A6000; flash-attn default (T4 Turing unsupported → xformers) | MIT (weights MIT; some submodules separate) | 3.30 GB | rejected primary: VRAM floor above one T4, heavy compile chain (spconv/kaolin/nvdiffrast) on Python 3.13 |
| TRELLIS.2-4B | image → PBR GLB | official ≥24 GB; int8 community builds ~11–15 GB peak | MIT model; default bg-remover CC BY-NC (swap required) | 16.5 GB | rejected: disk + non-commercial component + complexity |
| **TripoSR** (7,751★) | image → vertex-colour GLB | **~6 GB** default | **MIT** | 1.68 GB | **FALLBACK**: fast, fits easily, lower detail, no PBR texture |
| InstantMesh (4,675★) | image → mesh (Zero123++ multiview) | not officially stated; 2-GPU demo mode exists | Apache-2.0 code/weights | 7.27 GB total, selective ~3.2 GB | rejected: older quality, Python 3.10/torch 2.1 pins clash with Kaggle 3.13 |

### Why Hunyuan split across the two T4s works
Official combined shape+texture = 16 GB > 15 GB T4. But stages are separate
pipelines: shape (full 1.1B DiT) ≈6 GB on GPU 0, process exits and frees
VRAM; Paint-turbo texture runs alone on GPU 1 with model CPU offload.
Each stage fits one T4; the second GPU is used sequentially, not pooled.
Texture extensions (`custom_rasterizer`, `differentiable_renderer`) compile
from CUDA source — needs `nvcc` on Kaggle; script checks and degrades to
shape + TripoSR fallback if missing. T4 is Turing (sm_75): fp16 yes,
bf16/flash-attn no — script pins fp16 variant and no flash-attn.

### License — read before shipping (not legal advice)
Hunyuan3D-2 is **not** MIT/Apache. Tencent Hunyuan 3D 2.0 Community License:
- Commercial use allowed **outside EU, UK, South Korea** (India OK);
  no rights granted inside that excluded territory — app must not be
  distributed/used there with this asset, or use TripoSR (MIT) asset instead.
- Products with >1M monthly active users need a separate Tencent license.
- Tencent claims no rights in outputs; outputs must not be used to improve
  other AI models; acceptable-use policy applies; distributions of the
  model itself need license copy + Notice file (we ship only the GLB asset,
  not weights — still add attribution in README/NOTICE to be safe).
- Decision for owner at integration time: Hunyuan asset (best detail,
  territory limit) vs TripoSR asset (MIT, weaker). Generate both on Kaggle,
  choose with eyes open.

### Skills used
Installed: `image-to-3d` (hosted/paid route — rejected ₹0),
`3d-model-generation` (each::sense API — rejected paid),
`3d-asset-generation` (Atlas/fal paid + Blender — rejected),
`threejs-3d-generator` (Tripo API key — rejected paid),
`character-model`, `forma` (hard-surface parts, already in app),
`kaggle-research`, `threejs-loaders`, `threejs-performance`.
No new GitHub skill installed: searches found no maintained open-source
agent skill that beats the official Hunyuan/TripoSR repos for this job.

## Bundle
- `run_vex_kaggle.py` — stages check/setup/shape/texture/fallback/preview/report
- `vex_kaggle.ipynb` — Kaggle notebook wrapper (T4 x2, internet on)
- `requirements-kaggle.txt` — pinned deps (Python 3.13)
- `concept_prompt.txt` — generate a better concept image first (face quality
  in = face quality out; bundled `reference/vex3-full.png` has a weak face)
- `reference/vex3-full.png`, `vex3-face.png` — current Vex identity reference
- `INTEGRATION.md` — GLB → Three.js plan

## Exact steps once Kaggle link arrives
1. Open session link (credential-like: never store/repeat it), confirm
   accelerator = **GPU T4 x2**, internet on.
2. Upload `kaggle-vex/` as dataset or unzip in `/kaggle/working`; optionally
   add new concept PNG from `concept_prompt.txt`.
3. Run notebook cells (or `python run_vex_kaggle.py all --image <concept>`).
   Expected: setup+download ~16 GB (watch 20 GB disk; script warns),
   shape minutes-scale, texture longer with CPU offload. Bounded: one
   character, 50 steps, octree 380 (auto-retry 256 on OOM).
4. **Download checkpoints immediately** after shape and after texture
   (`vex_out/*.glb`, previews, `report.json` with SHA256) — Kaggle disk dies
   with the session.
5. Judge previews; if face/detail weak, rerun shape with new seed/concept
   (weights already downloaded, rerun is cheap) before session ends.
6. Bring GLB back → integration per `INTEGRATION.md` → GitHub push → CI
   green → release.

## Risks
- Texture stage OOM/compile failure on T4 → shape GLB + TripoSR fallback
  still deliver a usable asset; texture can be re-attempted at lower
  render size (edit `render_size/texture_size` 2048→1024 in pipeline config).
- Python 3.13 vs unpinned upstream deps → pinned requirements; torch kept
  from Kaggle image if CUDA works.
- Generated mesh: no rig, no morphs, possibly non-manifold/thin parts,
  back-of-head/hair hallucination from single front image. See INTEGRATION.
- License territory limit above.
