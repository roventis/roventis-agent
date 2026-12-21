#!/usr/bin/env python3
"""Convert Forma parts.glb -> parts.json geometry data for vex.js.
Forma is GPL-3.0, build-time only; only the generated mesh data ships."""
import json, struct, pathlib, sys

here = pathlib.Path(__file__).parent
data = (here / "parts.glb").read_bytes()
assert data[:4] == b"glTF", "not a GLB"
length = struct.unpack_from("<I", data, 8)[0]
off = 12
gltf, binchunk = None, b""
while off < length:
    clen, ctype = struct.unpack_from("<I4s", data, off)
    chunk = data[off + 8: off + 8 + clen]
    if ctype == b"JSON":
        gltf = json.loads(chunk)
    elif ctype == b"BIN\x00":
        binchunk = chunk
    off += 8 + clen

def accessor(idx):
    acc = gltf["accessors"][idx]
    view = gltf["bufferViews"][acc["bufferView"]]
    start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    comp = {5126: ("f", 4), 5123: ("H", 2), 5125: ("I", 4)}[acc["componentType"]]
    ncomp = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[acc["type"]]
    count = acc["count"] * ncomp
    vals = struct.unpack_from(f"<{count}{comp[0]}", binchunk, start)
    return [round(v, 5) for v in vals]

# node transforms (translation/rotation/scale), walk scene
def node_matrix(node):
    t = node.get("translation", [0, 0, 0])
    return t  # Forma parts are baked in world coords; translation only expected

parts = []
for node in gltf.get("nodes", []):
    if "mesh" not in node:
        continue
    mesh = gltf["meshes"][node["mesh"]]
    for prim in mesh["primitives"]:
        mat = gltf["materials"][prim["material"]].get("name", "darksteel") if "material" in prim else "darksteel"
        pos = accessor(prim["attributes"]["POSITION"])
        # glTF front is -Z; rotate 180deg around Y so front faces +Z (Three.js)
        pos = [(-v if i % 3 in (0, 2) else v) for i, v in enumerate(pos)]
        # Forma Z-up -> Three Y-up if needed: detect by bbox (ring should be flat in Y)
        parts.append({
            "name": node.get("name", "part"),
            "material": mat,
            "positions": pos,
            "normals": ([(-v if i % 3 in (0, 2) else v) for i, v in enumerate(accessor(prim["attributes"]["NORMAL"]))]
                        if "NORMAL" in prim["attributes"] else None),
            "indices": accessor(prim["indices"]) if "indices" in prim else None,
        })
out = here / "parts.json"
out.write_text(json.dumps(parts))
print(f"{len(parts)} parts, {out.stat().st_size} bytes")
for p in parts:
    xs = p["positions"][0::3]; ys = p["positions"][1::3]; zs = p["positions"][2::3]
    print(p["name"], p["material"],
          "x", round(min(xs),3), round(max(xs),3),
          "y", round(min(ys),3), round(max(ys),3),
          "z", round(min(zs),3), round(max(zs),3))
