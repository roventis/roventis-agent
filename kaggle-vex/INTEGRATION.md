# Integration plan: generated GLB → Roventis Agent Three.js Vex

## Asset targets (lightweight app, current exe 12 MB)
- Keep `vex_textured.glb` original as source asset in repo (Git LFS or
  release asset if >25 MB; do not bloat git history).
- Ship optimized copy: decimate to **40–60k faces** (pymeshlab quadric,
  preserve UVs), texture 2048 → **1024** (pet/panel display size),
  Draco or meshopt compression if loader cost acceptable.
  Target shipped size **≤3 MB**, load <300 ms on RTX 3050.
- Verify in preview.html first, then panel + pet; screenshot all 8 states.

## Loading
- `GLTFLoader` (threejs-loaders skill), center/scale to current Vex height,
  ground at y=0, front facing +Z, ACES tone mapping already in scene.
- Keep procedural Vex as instant fallback while GLB loads / on error.

## Animation strategy for a generated mesh (honest limits)
Generated GLB is a **static, unrigged, single mesh**: no bones, no morph
targets, mouth/eyes are texture+geometry, not separable parts. Options:
1. **Whole-body motion only (v1 integration):** idle float/breathing
   (scale/position), head-tilt approximation by rotating upper region via
   vertex-shader bend above neck height, aura/ring/particles carry state
   colour, speech bubble + evil voice carry talking. Lip-sync = subtle
   jaw-region shader displacement synced to TTS amplitude — approximate,
   may look wrong on close-up; gate behind visual QA.
2. **Head separation:** split mesh at neck plane in preprocessing
   (trimesh slicing + cap), head becomes child node → real head turn/
   mouse-follow, blink via eyelid overlay meshes or texture swap is NOT
   possible on baked texture — blink approximated by scaling eye-region
   vertices in shader. Feasible, medium risk of visible seam.
3. **Auto-rigging later:** open-source riggers (e.g. RigNet-style research
   code) are unreliable on generated topology; paid auto-rig APIs rejected
   (₹0). Do not promise skeletal animation from this asset.
4. **Hybrid (recommended if face matters most):** generated body/outfit
   GLB + keep procedural head? Style mismatch likely; only if screenshots
   prove it blends.

State expressions (idle/listening/thinking/speaking/tool/approval/error/
pilot) map to: aura colour/intensity, eye-glow overlay sprites at detected
eye positions (manual placement once), head tilt, float speed, bubble text.
Click = push-to-talk unchanged (raycast on GLB).

## QA gates before release
- Preview screenshots front/3-4/back + face close-up inspected; face must
  beat current vex3-face.png or asset is rejected and current Vex stays.
- FPS idle cap + pet CPU check; exe size delta reported.
- License decision recorded (Hunyuan territory limit vs TripoSR MIT),
  attribution added to README/NOTICE.
- GitHub push, CI green (Windows+Ubuntu), release with SHA256, auto-update
  asset path unchanged.
