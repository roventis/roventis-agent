#!/usr/bin/env python3
"""Clarity pass v2.2.1: lift double-darkened vertex colours, de-mottle by
graph smoothing, face-region lift. In-place on generated/vex-generated.glb
(original recoverable from git history / Hunyuan shape + concept)."""
import json, struct, pathlib
import numpy as np

P = pathlib.Path(__file__).parent / "generated/vex-generated.glb"
d = P.read_bytes()
jl = struct.unpack("<I", d[12:16])[0]
g = json.loads(d[20:20 + jl])
off = 20 + jl
bl = struct.unpack("<I", d[off:off + 4])[0]
bin_off = off + 8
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
c = col[:, :3].astype(np.float64) / 255.0
print("before mean", (c.mean(0) * 255).round(1))

# de-mottle: 3 rounds neighbour averaging over face graph, blend 0.4
for _ in range(3):
    acc_c = np.zeros_like(c); cnt = np.zeros(len(c))
    for a, b in [(0, 1), (1, 2), (2, 0), (1, 0), (2, 1), (0, 2)]:
        np.add.at(acc_c, idx[:, a], c[idx[:, b]])
        np.add.at(cnt, idx[:, a], 1)
    c = 0.6 * c + 0.4 * (acc_c / np.maximum(cnt, 1)[:, None])

# gamma lift (colours were double-darkened: mean ~15/255)
c = np.power(np.clip(c, 0, 1), 0.70)
# saturation + contrast around luminance
lum = c @ np.array([0.2126, 0.7152, 0.0722])
c = np.clip(lum[:, None] + (c - lum[:, None]) * 1.18, 0, 1)
c = np.clip((c - 0.5) * 1.05 + 0.50, 0, 1)
# face-region lift: upper body + front-facing area (head band y 0.62..0.95)
y, z = pos[:, 1], pos[:, 2]
face = np.clip((y - 0.55) / 0.25, 0, 1) * np.clip((z - 0.02) / 0.18, 0, 1)
c = np.clip(c * (1 + 0.35 * face[:, None]) + 0.03 * face[:, None], 0, 1)
# de-purple: projection sampled violet backdrop; pull blue down, lift green
c[:, 2] *= 0.72; c[:, 1] = np.clip(c[:, 1] * 1.25 + 0.015, 0, 1)
# red accents (trim/gem/eyes) pop
red = np.clip((c[:, 0] - c[:, 1]) * 2.2, 0, 1)
c[:, 0] = np.clip(c[:, 0] * (1 + 0.35 * red), 0, 1)

out = np.empty_like(col)
out[:, :3] = np.round(np.clip(c, 0, 1) * 255).astype(np.uint8)
out[:, 3] = 255
print("after mean", out[:, :3].mean(0).round(1),
      "lum p10/50/90", np.percentile(out[:, :3].mean(1), [10, 50, 90]).round(1))
buf = bytearray(d)
buf[col_off:col_off + out.nbytes] = out.tobytes()
P.write_bytes(bytes(buf))
print("wrote", P, P.stat().st_size)
