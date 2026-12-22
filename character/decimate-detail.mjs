// v3.1 detail pass: decimate Hunyuan Paint GLB to ~300k faces (was 120k,
// the clay look), enhance 2048 texture (contrast/saturation/unsharp),
// derive a grayscale bump map from texture luminance, embed as
// normalTexture slot (vex.js reads it as bumpMap). UVs preserved.
// Deps (build-time only): npm i @gltf-transform/core @gltf-transform/functions meshoptimizer sharp
// Usage: NODE_PATH=/tmp/vexdeps/node_modules node decimate-detail.mjs <src> <dst> [ratio]
import { NodeIO } from '@gltf-transform/core';
import { weld, simplify, prune, dedup } from '@gltf-transform/functions';
import { MeshoptSimplifier } from 'meshoptimizer';
import sharp from 'sharp';
import fs from 'node:fs';

const src = process.argv[2], dst = process.argv[3];
const ratio = parseFloat(process.argv[4] || '0.5');
const io = new NodeIO();
const doc = await io.read(src);
await MeshoptSimplifier.ready;
await doc.transform(
  weld(),
  simplify({ simplifier: MeshoptSimplifier, ratio, error: 0.001, lockBorder: true }),
  prune(), dedup(),
);
for (const tex of doc.getRoot().listTextures()) {
  const img = Buffer.from(tex.getImage());
  const meta = await sharp(img).metadata();
  const enhanced = await sharp(img)
    .resize(2048, 2048, { fit: 'fill' })
    .modulate({ saturation: 1.14, brightness: 1.015 })
    .linear(1.10, -11)
    .sharpen({ sigma: 1.6, m1: 1.1, m2: 2.2 })
    .jpeg({ quality: 90, mozjpeg: true }).toBuffer();
  console.log('baseColor', meta.width + 'x' + meta.height, img.length, '-> 2048 enhanced', enhanced.length);
  tex.setImage(new Uint8Array(enhanced)); tex.setMimeType('image/jpeg');
  const bump = await sharp(img)
    .resize(1024, 1024, { fit: 'fill' })
    .grayscale().linear(1.25, -28).blur(0.7)
    .jpeg({ quality: 85, mozjpeg: true }).toBuffer();
  const bumpTex = doc.createTexture('vex-bump')
    .setImage(new Uint8Array(bump)).setMimeType('image/jpeg');
  for (const mat of doc.getRoot().listMaterials()) mat.setNormalTexture(bumpTex);
  console.log('bump 1024 derived', bump.length);
}
await io.write(dst, doc);
const prim = doc.getRoot().listMeshes()[0].listPrimitives()[0];
console.log('verts', prim.getAttribute('POSITION').getCount(),
  'faces', prim.getIndices().getCount() / 3,
  'uv', !!prim.getAttribute('TEXCOORD_0'),
  'bytes', fs.statSync(dst).size);
