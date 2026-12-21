#!/usr/bin/env python3
"""Re-project concept colours onto generated Vex vertices (front view),
then clarity lift. Model x[-0.44,0.44] y[-1,0.99]; concept char bbox
x[181,1013] y[0,2045] in 1152x2048. Back verts: mirrored sample, darkened."""
import json, struct, pathlib
import numpy as np
from PIL import Image, ImageFilter

root = pathlib.Path(__file__).parent.parent
P = pathlib.Path(__file__).parent / "generated/vex-generated.glb"
im = Image.open(root / "kaggle-vex/reference/concept.png").convert("RGB")
im = im.filter(ImageFilter.UnsharpMask(radius=2, percent=140, threshold=2))
img = np.asarray(im).astype(np.float64) / 255.0
H, W = img.shape[:2]

d = P.read_bytes(); jl = struct.unpack("<I", d[12:16])[0]
g = json.loads(d[20:20 + jl]); off = 20 + jl; bin_off = off + 8
prim = g["meshes"][0]["primitives"][0]
def acc(i):
    a = g["accessors"][i]; bv = g["bufferViews"][a["bufferView"]]
    s = bin_off + bv.get("byteOffset", 0) + a.get("byteOffset", 0)
    t = {5126: np.float32, 5123: np.uint16, 5125: np.uint32, 5121: np.uint8}[a["componentType"]]
    n = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[a["type"]]
    return np.frombuffer(d, dtype=t, count=a["count"] * n, offset=s).reshape(-1, n), s

pos, _ = acc(prim["attributes"]["POSITION"])
col, col_off = acc(prim["attributes"]["COLOR_0"])
idx, _ = acc(prim["indices"]); idx = idx.ravel().reshape(-1, 3)
# vertex normals from faces
fn = np.cross(pos[idx[:,1]]-pos[idx[:,0]], pos[idx[:,2]]-pos[idx[:,0]])
nrm = np.zeros_like(pos)
for k in range(3): np.add.at(nrm, idx[:,k], fn)
nrm /= np.maximum(np.linalg.norm(nrm,axis=1,keepdims=True),1e-9)

# model -> concept pixel (character centre x~597, width 832 for model width .87;
# height: model 1.99 -> concept 2045px, top aligned)
u = 597 + pos[:, 0] * (832 / 0.87) * 0.92
v = (0.992 - pos[:, 1]) / 1.992 * 2045
def sample(uu, vv):
    uu = np.clip(uu, 0, W - 1).astype(int); vv = np.clip(vv, 0, H - 1).astype(int)
    return img[vv, uu]

front = sample(u, v)
back = sample(2 * 597 - u, v) * 0.55
w = np.clip(nrm[:, 2] * 0.5 + 0.5, 0, 1)[:, None]  # facing weight
c = front * w + back * (1 - w)
# side verts blend toward local average to avoid streaks
for _ in range(2):
    acc_c = np.zeros_like(c); cnt = np.zeros(len(c))
    for a, b in [(0,1),(1,2),(2,0),(1,0),(2,1),(0,2)]:
        np.add.at(acc_c, idx[:, a], c[idx[:, b]]); np.add.at(cnt, idx[:, a], 1)
    c = 0.65 * c + 0.35 * (acc_c / np.maximum(cnt, 1)[:, None])
# clarity lift: concept coat is near-black; lift shadows, keep reds
c = np.power(np.clip(c, 0, 1), 0.78)
lum = c @ np.array([0.2126, 0.7152, 0.0722])
c = np.clip(lum[:, None] + (c - lum[:, None]) * 1.22, 0, 1)
y, z = pos[:, 1], pos[:, 2]
face = np.clip((y - 0.55) / 0.25, 0, 1) * np.clip((z - 0.02) / 0.18, 0, 1)
c = np.clip(c * (1 + 0.30 * face[:, None]) + 0.025 * face[:, None], 0, 1)
out = np.empty_like(col)
out[:, :3] = np.round(np.clip(c, 0, 1) * 255).astype(np.uint8); out[:, 3] = 255
print("reprojected mean", out[:, :3].mean(0).round(1))
buf = bytearray(d); buf[col_off:col_off + out.nbytes] = out.tobytes()
P.write_bytes(bytes(buf)); print("wrote", P.stat().st_size)
