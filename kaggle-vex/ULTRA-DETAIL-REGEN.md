# Ultra-detail Vex regen bundle notes (ready, NOT run)

Goal: beat v3.1 local pass (301,862 faces in app from 603,724-face source).
Local ceiling is the generated geometry/texture itself: fingers merged,
lips/eyes are texture, face head tilts down. Only a regen fixes those.

## Needs from user
- Fresh Kaggle session link, 2x T4 (previous sessions expired).
- Optional new concept image with: hands open, fingers separated and
  visible, face straight to camera (head not tilted), lips/eyes large
  and sharp, dress fabric seams/trim crisp. Image-to-3D copies input.

## Run (known-good flow, ~65 min last time)
```
python run_vex_kaggle.py all --image reference/concept-clearface.png \
  --octree 512 --steps 60 --seed 12345
```
- `--octree 512` (script default 380, auto-retry 256 on OOM): higher
  marching-cubes resolution = sharper fingers/ears/nose geometry.
  T4 15GB: shape peak was 6.1GB at 380; 512 may OOM -> script retries
  256 (worse) — prefer manual retry at 448 before accepting 256.
- `--steps 60` (default 50): cleaner shape diffusion, ~+20% shape time.
- Paint texture: direct-CUDA GPU1, no CPU offload (already patched);
  needs diffusion_pytorch_model.bin 7.325GB; delete shape DiT weights
  before paint for disk (20GB cap). Texture is fixed 2048 in Paint v2;
  no 4096 option in this pipeline — detail gain is geometry-side.
- Python 3.13 pins: pymeshlab 2023.12.post3, onnxruntime-gpu 1.20.2,
  xatlas 0.0.11 (already in requirements-kaggle.txt).

## Integrate (local, after download)
```
node character/decimate-detail.mjs <new_textured.glb> \
  character/generated/vex-generated.glb 0.5
python3 character/build-single.py
```
Keep ratio 0.5 (~300k faces); if source >700k faces use ratio to land
280-320k. Screenshot front/face/hand/leg before/after
(`?face=1`, `?cam=x,y,z,tx,ty,tz`), honest per-part verdict, then
release. License: Tencent Community License (India OK, no EU/UK/SK,
>1M MAU separate license).
