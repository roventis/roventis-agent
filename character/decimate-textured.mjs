// Decimate Hunyuan Paint textured GLB preserving UVs (v2.2.2).
// Deps (build-time only, not shipped): npm i @gltf-transform/core
//   @gltf-transform/functions meshoptimizer sharp
// Usage: node decimate-textured.mjs <src.glb> <dst.glb> [ratio] [texSize]
// Shipped: ratio 0.217 -> 119,930 faces, texture 2048 JPEG q88, 4.35 MB.
// Output uses interleaved attributes (byteStride); vex.js deinterleaves.
import { NodeIO } from '@gltf-transform/core';
import { weld, simplify, prune, dedup } from '@gltf-transform/functions';
import { MeshoptSimplifier } from 'meshoptimizer';
import sharp from 'sharp';
import fs from 'node:fs';

const src = process.argv[2], dst = process.argv[3];
const ratio = parseFloat(process.argv[4] || '0.217');
const texSize = parseInt(process.argv[5] || '1024');
const io = new NodeIO();
const doc = await io.read(src);
await MeshoptSimplifier.ready;
await doc.transform(
  weld(),
  simplify({ simplifier: MeshoptSimplifier, ratio, error: 0.002, lockBorder: true }),
  prune(), dedup(),
);
// resize + jpeg-encode baseColor texture
for (const tex of doc.getRoot().listTextures()) {
  const img = tex.getImage();
  const meta = await sharp(Buffer.from(img)).metadata();
  const out = await sharp(Buffer.from(img))
    .resize(texSize, texSize, { fit: 'fill' })
    .jpeg({ quality: 88, mozjpeg: true }).toBuffer();
  console.log('texture', meta.width+'x'+meta.height, img.byteLength, '->', texSize, out.length);
  tex.setImage(new Uint8Array(out)); tex.setMimeType('image/jpeg');
}
await io.write(dst, doc);
const prim = doc.getRoot().listMeshes()[0].listPrimitives()[0];
console.log('verts', prim.getAttribute('POSITION').getCount(),
  'faces', prim.getIndices().getCount()/3,
  'uv', !!prim.getAttribute('TEXCOORD_0'),
  'bytes', fs.statSync(dst).size);
