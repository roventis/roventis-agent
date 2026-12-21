#!/usr/bin/env python3
"""Vex detailed 3D generation on Kaggle 2x Tesla T4 (15 GB each, never pooled).

Primary: Hunyuan3D-2 full shape model on GPU 0, then Hunyuan3D-Paint-turbo
texture in a SEPARATE process on GPU 1 (sequential, VRAM freed between stages;
official combined figure is 16 GB, which exceeds one T4).
Fallback: TripoSR (MIT, ~6 GB) if Hunyuan setup/texture fails.

Stages (each checkpointed to ./vex_out so a Kaggle timeout loses nothing):
  check -> setup -> shape -> texture -> preview -> report
Run all:  python run_vex_kaggle.py all --image reference/vex3-full.png
"""
import argparse, hashlib, json, os, shutil, subprocess, sys, time
from pathlib import Path

ROOT = Path(__file__).resolve().parent
OUT = ROOT / "vex_out"
WORK = ROOT / "work"
HUNYUAN_COMMIT = "f8db63096c8282cb27354314d896feba5ba6ff8a"  # main @ 2025-10-28
TRIPOSR_COMMIT = "107cefdc244c39106fa830359024f6a2f1c78871"

# Selective downloads only (safetensors, no duplicate .ckpt/.bin):
# Kaggle disk is ~20 GB; full repos are 25-75 GB and will not fit.
DOWNLOADS = [
    # (repo, [files], local subdir)
    ("tencent/Hunyuan3D-2",
     ["hunyuan3d-dit-v2-0/config.yaml",
      "hunyuan3d-dit-v2-0/model.fp16.safetensors"], "models/hunyuan"),
    ("tencent/Hunyuan3D-2",
     ["hunyuan3d-delight-v2-0/feature_extractor/preprocessor_config.json",
      "hunyuan3d-delight-v2-0/model_index.json",
      "hunyuan3d-delight-v2-0/scheduler/scheduler_config.json",
      "hunyuan3d-delight-v2-0/text_encoder/config.json",
      "hunyuan3d-delight-v2-0/text_encoder/model.safetensors",
      "hunyuan3d-delight-v2-0/tokenizer/merges.txt",
      "hunyuan3d-delight-v2-0/tokenizer/special_tokens_map.json",
      "hunyuan3d-delight-v2-0/tokenizer/tokenizer_config.json",
      "hunyuan3d-delight-v2-0/tokenizer/vocab.json",
      "hunyuan3d-delight-v2-0/unet/config.json",
      "hunyuan3d-delight-v2-0/unet/diffusion_pytorch_model.safetensors",
      "hunyuan3d-delight-v2-0/vae/config.json",
      "hunyuan3d-delight-v2-0/vae/diffusion_pytorch_model.safetensors"],
     "models/hunyuan"),
    ("tencent/Hunyuan3D-2",
     ["hunyuan3d-paint-v2-0-turbo/feature_extractor/preprocessor_config.json",
      "hunyuan3d-paint-v2-0-turbo/image_encoder/config.json",
      "hunyuan3d-paint-v2-0-turbo/image_encoder/model.safetensors",
      "hunyuan3d-paint-v2-0-turbo/model_index.json",
      "hunyuan3d-paint-v2-0-turbo/scheduler/scheduler_config.json",
      "hunyuan3d-paint-v2-0-turbo/text_encoder/config.json",
      "hunyuan3d-paint-v2-0-turbo/tokenizer/merges.txt",
      "hunyuan3d-paint-v2-0-turbo/tokenizer/special_tokens_map.json",
      "hunyuan3d-paint-v2-0-turbo/tokenizer/tokenizer_config.json",
      "hunyuan3d-paint-v2-0-turbo/tokenizer/vocab.json",
      "hunyuan3d-paint-v2-0-turbo/unet/config.json",
      "hunyuan3d-paint-v2-0-turbo/unet/diffusion_pytorch_model.safetensors",
      "hunyuan3d-paint-v2-0-turbo/unet/modules.py",
      "hunyuan3d-paint-v2-0-turbo/vae/config.json"],
     "models/hunyuan"),
]
# NOTE: paint text_encoder/vae ship only .bin upstream; setup() fetches those
# two files additionally (~1.7 GB) — see EXTRA_BIN_FILES.
EXTRA_BIN_FILES = [
    "hunyuan3d-paint-v2-0-turbo/text_encoder/pytorch_model.bin",
    "hunyuan3d-paint-v2-0-turbo/vae/diffusion_pytorch_model.bin",
]
EXPECTED_GB = 4.93 + 4.31 + 6.65  # shape + delight + paint(safetensors+bin)


def log(*a):
    print(f"[{time.strftime('%H:%M:%S')}]", *a, flush=True)


def run(cmd, env=None, cwd=None, check=True):
    log("$", " ".join(map(str, cmd)))
    r = subprocess.run(cmd, env={**os.environ, **(env or {})}, cwd=cwd)
    if check and r.returncode != 0:
        raise SystemExit(f"FAILED ({r.returncode}): {cmd}")
    return r.returncode


def sha256(p: Path):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def stage_check():
    OUT.mkdir(exist_ok=True)
    info = {"python": sys.version, "time": time.time()}
    run(["nvidia-smi"], check=False)
    try:
        import torch
        info["torch"] = torch.__version__
        info["cuda"] = torch.version.cuda
        info["gpus"] = [
            {"name": torch.cuda.get_device_name(i),
             "vram_gb": round(torch.cuda.get_device_properties(i).total_memory / 1e9, 1),
             "capability": torch.cuda.get_device_capability(i)}
            for i in range(torch.cuda.device_count())]
    except Exception as e:  # noqa
        info["torch_error"] = str(e)
    info["disk_free_gb"] = round(shutil.disk_usage(ROOT).free / 1e9, 1)
    info["ram_gb"] = round(os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES") / 1e9, 1)
    (OUT / "env.json").write_text(json.dumps(info, indent=2))
    log(json.dumps(info, indent=2))
    if info["disk_free_gb"] < EXPECTED_GB + 4:
        log(f"WARNING: free disk {info['disk_free_gb']}GB < models {EXPECTED_GB:.0f}GB + headroom. "
            "Delete caches / use shape-only or TripoSR fallback.")
    return info


def stage_setup():
    WORK.mkdir(exist_ok=True)
    # 1) Python deps (pinned; Kaggle Python 3.13, T4 = Turing sm_75, fp16 only,
    #    no flash-attn). Keep preinstalled torch if CUDA works.
    try:
        import torch
        assert torch.cuda.is_available()
        log("torch OK:", torch.__version__, torch.version.cuda)
    except Exception:
        run([sys.executable, "-m", "pip", "install", "-q",
             "torch==2.6.0", "torchvision==0.21.0",
             "--index-url", "https://download.pytorch.org/whl/cu124"])
    run([sys.executable, "-m", "pip", "install", "-q", "-r",
         str(ROOT / "requirements-kaggle.txt")])
    # 2) Hunyuan code at pinned commit (inspect-then-run on Kaggle only).
    repo = WORK / "Hunyuan3D-2"
    if not repo.exists():
        run(["git", "clone", "--filter=blob:none",
             "https://github.com/Tencent-Hunyuan/Hunyuan3D-2.git", str(repo)])
        run(["git", "-C", str(repo), "checkout", HUNYUAN_COMMIT])
    run([sys.executable, "-m", "pip", "install", "-q", "-e", str(repo), "--no-deps"])
    # 3) Texture CUDA extensions (need nvcc; if absent, shape-only + fallback).
    if shutil.which("nvcc"):
        for ext in ["hy3dgen/texgen/custom_rasterizer",
                    "hy3dgen/texgen/differentiable_renderer"]:
            rc = run([sys.executable, "setup.py", "install"],
                     cwd=repo / ext, check=False)
            log(ext, "rc=", rc)
    else:
        log("WARNING: nvcc not found — texture extensions cannot build; "
            "shape stage still works, texture may fail -> TripoSR fallback.")
    # 4) Selective model download with size report.
    from huggingface_hub import hf_hub_download
    total = 0
    for repo_id, files, sub in DOWNLOADS:
        for f in files:
            p = hf_hub_download(repo_id, f, local_dir=WORK / sub)
            total += Path(p).stat().st_size
    for f in EXTRA_BIN_FILES:
        p = hf_hub_download("tencent/Hunyuan3D-2", f, local_dir=WORK / "models/hunyuan")
        total += Path(p).stat().st_size
    log(f"models downloaded: {total/1e9:.2f} GB")
    (OUT / "setup_done.json").write_text(json.dumps(
        {"models_gb": round(total / 1e9, 2), "commit": HUNYUAN_COMMIT}, indent=2))


def _shape_worker(image, seed, steps, octree):
    """Runs in subprocess with CUDA_VISIBLE_DEVICES=0."""
    import torch
    from PIL import Image
    from hy3dgen.rembg import BackgroundRemover
    from hy3dgen.shapegen import Hunyuan3DDiTFlowMatchingPipeline
    img = Image.open(image).convert("RGBA")
    if img.getchannel("A").getextrema()[0] == 255:  # opaque -> remove bg
        img = BackgroundRemover()(img)
    img.save(OUT / "input_rgba.png")
    pipe = Hunyuan3DDiTFlowMatchingPipeline.from_pretrained(
        str(WORK / "models/hunyuan"), subfolder="hunyuan3d-dit-v2-0",
        variant="fp16", device="cuda")
    t0 = time.time()
    mesh = pipe(image=img, num_inference_steps=steps, octree_resolution=octree,
                num_chunks=20000, generator=torch.manual_seed(seed),
                output_type="trimesh")[0]
    mesh.export(OUT / "vex_shape.glb")
    log(f"shape done {time.time()-t0:.0f}s faces={len(mesh.faces)} "
        f"peakVRAM={torch.cuda.max_memory_allocated()/1e9:.1f}GB")


def _texture_worker(image):
    """Runs in subprocess with CUDA_VISIBLE_DEVICES=1 (or 0 if single GPU)."""
    import torch, trimesh
    from PIL import Image
    from hy3dgen.texgen import Hunyuan3DPaintPipeline
    mesh = trimesh.load(OUT / "vex_shape.glb", force="mesh")
    img = Image.open(OUT / "input_rgba.png").convert("RGBA")
    pipe = Hunyuan3DPaintPipeline.from_pretrained(str(WORK / "models/hunyuan"))
    try:
        pipe.enable_model_cpu_offload()  # keep peak VRAM under T4 15 GB
    except Exception as e:  # noqa
        log("cpu_offload unavailable:", e)
    t0 = time.time()
    textured = pipe(mesh, image=img)
    textured.export(OUT / "vex_textured.glb")
    log(f"texture done {time.time()-t0:.0f}s "
        f"peakVRAM={torch.cuda.max_memory_allocated()/1e9:.1f}GB")


def _spawn(fn_name, gpu, *args):
    code = (f"import run_vex_kaggle as m; m.{fn_name}(*{args!r})")
    return run([sys.executable, "-c", code], cwd=ROOT,
               env={"CUDA_VISIBLE_DEVICES": str(gpu),
                    "PYTORCH_CUDA_ALLOC_CONF": "expandable_segments:True"},
               check=False)


def stage_shape(image, seed=12345, steps=50, octree=380):
    rc = _spawn("_shape_worker", 0, image, seed, steps, octree)
    if rc != 0:
        log("shape failed at octree", octree, "-> retry octree 256")
        rc = _spawn("_shape_worker", 0, image, seed, steps, 256)
    if rc != 0:
        raise SystemExit("shape stage failed; see log above")
    log("checkpoint:", OUT / "vex_shape.glb")


def stage_texture(image, gpu=1):
    rc = _spawn("_texture_worker", gpu, image)
    if rc != 0 and gpu != 0:
        log("texture on GPU1 failed -> retry GPU0")
        rc = _spawn("_texture_worker", 0, image)
    if rc != 0:
        log("TEXTURE FAILED. vex_shape.glb is checkpointed; run fallback stage.")
        return False
    log("checkpoint:", OUT / "vex_textured.glb")
    return True


def stage_fallback(image):
    """TripoSR: MIT, ~6 GB VRAM, vertex-colour GLB. Lower detail, always fits."""
    repo = WORK / "TripoSR"
    if not repo.exists():
        run(["git", "clone", "--filter=blob:none",
             "https://github.com/VAST-AI-Research/TripoSR.git", str(repo)])
        run(["git", "-C", str(repo), "checkout", TRIPOSR_COMMIT])
    run([sys.executable, "-m", "pip", "install", "-q", "-r",
         str(repo / "requirements.txt")], check=False)
    run([sys.executable, "run.py", str(Path(image).resolve()),
         "--output-dir", str(OUT / "triposr"), "--model-save-format", "glb",
         "--mc-resolution", "384"], cwd=repo,
        env={"CUDA_VISIBLE_DEVICES": "0"})


def stage_preview():
    """Turntable PNGs from the best available GLB (pyrender, else matplotlib)."""
    import trimesh
    src = OUT / "vex_textured.glb"
    if not src.exists():
        src = OUT / "vex_shape.glb"
    mesh = trimesh.load(src, force="mesh")
    log(f"preview source={src.name} faces={len(mesh.faces)} "
        f"verts={len(mesh.vertices)} watertight={mesh.is_watertight}")
    try:
        import numpy as np, pyrender
        scene = pyrender.Scene(bg_color=[0.08, 0.05, 0.12, 1.0])
        scene.add(pyrender.Mesh.from_trimesh(mesh, smooth=True))
        r = pyrender.OffscreenRenderer(768, 768)
        for name, az in [("front", 0), ("three_quarter", 35), ("back", 180)]:
            cam = pyrender.PerspectiveCamera(yfov=np.pi / 3)
            a = np.deg2rad(az)
            pose = np.eye(4)
            pose[:3, 3] = [2.2 * np.sin(a), 0.2, 2.2 * np.cos(a)]
            # look-at origin
            fwd = -pose[:3, 3] / np.linalg.norm(pose[:3, 3])
            right = np.cross([0, 1, 0], fwd); right /= np.linalg.norm(right)
            up = np.cross(fwd, right)
            pose[:3, 0], pose[:3, 1], pose[:3, 2] = right, up, -fwd
            node = scene.add(cam, pose=pose)
            scene.add(pyrender.DirectionalLight(intensity=3), pose=pose)
            color, _ = r.render(scene)
            from PIL import Image
            Image.fromarray(color).save(OUT / f"preview_{name}.png")
            scene.remove_node(node)
        r.delete()
    except Exception as e:  # noqa
        log("pyrender preview failed, matplotlib fallback:", e)
        import matplotlib
        matplotlib.use("Agg")
        import matplotlib.pyplot as plt
        m = mesh.copy()
        if len(m.faces) > 30000:
            m = m.simplify_quadric_decimation(30000)
        fig = plt.figure(figsize=(8, 8))
        ax = fig.add_subplot(111, projection="3d")
        ax.plot_trisurf(m.vertices[:, 0], m.vertices[:, 2], m.vertices[:, 1],
                        triangles=m.faces, color="#7a4fd0", linewidth=0)
        ax.set_axis_off(); ax.view_init(elev=10, azim=-60)
        fig.savefig(OUT / "preview_front.png", dpi=110)
    log("previews in", OUT)


def stage_report():
    files = {}
    for p in sorted(OUT.rglob("*")):
        if p.is_file():
            files[str(p.relative_to(OUT))] = {
                "mb": round(p.stat().st_size / 1e6, 2), "sha256": sha256(p)}
    report = {"files": files, "primary": "Hunyuan3D-2 shape + Paint-turbo",
              "fallback": "TripoSR", "gpus": "2xT4 sequential, never pooled"}
    (OUT / "report.json").write_text(json.dumps(report, indent=2))
    log(json.dumps(report, indent=2))
    log("DOWNLOAD vex_out/vex_textured.glb (or vex_shape.glb) + previews + "
        "report.json NOW — Kaggle disk is ephemeral.")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("stage", choices=["check", "setup", "shape", "texture",
                                      "fallback", "preview", "report", "all"])
    ap.add_argument("--image", default=str(ROOT / "reference/vex3-full.png"))
    ap.add_argument("--seed", type=int, default=12345)
    ap.add_argument("--steps", type=int, default=50)
    ap.add_argument("--octree", type=int, default=380)
    a = ap.parse_args()
    OUT.mkdir(exist_ok=True)
    if a.stage in ("check", "all"):
        stage_check()
    if a.stage in ("setup", "all"):
        stage_setup()
    if a.stage in ("shape", "all"):
        stage_shape(a.image, a.seed, a.steps, a.octree)
    if a.stage in ("texture", "all"):
        ok = stage_texture(a.image)
        if not ok and a.stage == "all":
            stage_fallback(a.image)
    if a.stage == "fallback":
        stage_fallback(a.image)
    if a.stage in ("preview", "all"):
        stage_preview()
    if a.stage in ("report", "all"):
        stage_report()


if __name__ == "__main__":
    main()
