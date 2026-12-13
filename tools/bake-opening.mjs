// From the repo root: node tools/bake-opening.mjs ../Alopex_Website/site
// Uses the website's installed Three.js and sharp. The client only needs the
// resulting geometry, with each particle's pigment sampled at rest.
import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { createRequire } from 'node:module';
import { runInNewContext } from 'node:vm';

const site = resolve(process.argv[2]);
const require = createRequire(resolve(site, 'package.json'));
const sharp = require('sharp');
const three = resolve(site, 'node_modules/three');
const load = file => import(pathToFileURL(resolve(three, file)));
const T = await load('build/three.module.js');
const { MeshSurfaceSampler } = await load('examples/jsm/math/MeshSurfaceSampler.js');
const decoder = readFileSync(resolve(three, 'examples/jsm/libs/draco/gltf/draco_decoder.js'), 'utf8');
const draco = await runInNewContext(decoder + '\nDracoDecoderModule()', { console });
const glb = readFileSync(resolve(site, 'public/models/AloHead.glb'));
const end = 20 + glb.readUInt32LE(12);
const model = JSON.parse(glb.subarray(20, end));
const group = new T.Group();
for (const node of model.nodes) {
  const primitive = model.meshes[node.mesh].primitives[0];
  const ext = primitive.extensions.KHR_draco_mesh_compression;
  const view = model.bufferViews[ext.bufferView];
  const offset = end + 8 + (view.byteOffset ?? 0);
  const reader = new draco.Decoder(), buffer = new draco.DecoderBuffer(), mesh = new draco.Mesh();
  buffer.Init(new Int8Array(glb.buffer, glb.byteOffset + offset, view.byteLength), view.byteLength);
  const status = reader.DecodeBufferToMesh(buffer, mesh);
  if (!status.ok()) throw new Error(status.error_msg());
  const geo = new T.BufferGeometry();
  for (const [attr, id] of Object.entries(ext.attributes)) {
    const a = reader.GetAttributeByUniqueId(mesh, id), values = new draco.DracoFloat32Array();
    reader.GetAttributeFloatForAllPoints(mesh, a, values);
    const data = Float32Array.from({length: values.size()}, (_, i) => values.GetValue(i));
    geo.setAttribute(attr === 'TEXCOORD_0' ? 'uv' : attr.toLowerCase(), new T.BufferAttribute(data, a.num_components()));
    draco.destroy(values);
  }
  const face = new draco.DracoInt32Array(), indices = [];
  for (let i = 0; i < mesh.num_faces(); ++i) {
    reader.GetFaceFromMesh(mesh, i, face);
    indices.push(face.GetValue(0), face.GetValue(1), face.GetValue(2));
  }
  geo.setIndex(indices);
  for (const item of [face, mesh, buffer, reader]) draco.destroy(item);
  const object = new T.Mesh(geo);
  object.name = node.name;
  object.position.fromArray(node.translation);
  object.quaternion.fromArray(node.rotation);
  object.scale.fromArray(node.scale);
  group.add(object);
}
// Match scene.ts, including the box of the transformed local bounds.
const bounds = new T.Box3().setFromObject(group);
const center = bounds.getCenter(new T.Vector3()), scale = 5.5 / bounds.getSize(new T.Vector3()).y;
for (const mesh of group.children) {
  mesh.geometry.applyMatrix4(mesh.matrixWorld).translate(-center.x, -center.y, -center.z).scale(scale, scale, scale);
  mesh.position.setScalar(0);
  mesh.quaternion.identity();
  mesh.scale.setScalar(1);
}

const skull = group.getObjectByName('AloSkull').geometry;
const edges = new T.EdgesGeometry(skull, 10).attributes.position;
const positions = [], keys = new Map();
const point = (attr, i) => new T.Vector3().fromBufferAttribute(attr, i);
const fixed = v => v.toArray().map(n => Math.round(n * 8192));
function index(v) {
  const key = fixed(v).join(',');
  if (!keys.has(key)) {
    keys.set(key, positions.length);
    positions.push(v);
  }
  return keys.get(key);
}
const faces = Array.from(skull.index.array, i => index(point(skull.attributes.position, i)));
// Same cell ordering as fox-intro.ts.
function chunk(p, k) {
  const [x,y,z] = p.toArray().map(n => Math.floor(n * k / 1.15));
  const s = Math.sin(x * 127.1 + y * 311.7 + z * 74.7) * 43758.5453;
  return s - Math.floor(s);
}
const wires = [];
for (let i = 0; i < edges.count; i += 2) {
  const a = point(edges, i), b = point(edges, i+1), mid = a.clone().lerp(b, .5);
  wires.push([index(a), index(b), .85 * chunk(mid, 1) + .15 * chunk(mid, 9.1)]);
}

const count = 42000;
const output = Buffer.alloc(12 + positions.length * 6 + faces.length * 2 + wires.length * 5 + count * 16);
let at = 0;
function xyz(v) { for (const n of fixed(v)) at = output.writeInt16LE(n, at); }
for (const n of [positions.length, faces.length / 3, wires.length]) at = output.writeUInt32LE(n, at);
positions.forEach(xyz);
for (const n of faces) at = output.writeUInt16LE(n, at);
for (const [a,b,order] of wires) {
  at = output.writeUInt16LE(a, at);
  at = output.writeUInt16LE(b, at);
  output[at++] = Math.round(order * 255);
}
const { data, info } = await sharp(resolve(site, 'public/directions/models/fox-basecolor-512.webp'))
  .removeAlpha().raw().toBuffer({ resolveWithObject: true });
let seed = 816;
const random = () => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296);
const sampler = new MeshSurfaceSampler(group.getObjectByName('AloHead')).setRandomGenerator(random).build();
const p = new T.Vector3(), normal = new T.Vector3(), uv = new T.Vector2();
const texel = (n, size) => Math.max(0, Math.min(size - 1, Math.floor(n * size)));
for (let i = 0; i < count; ++i) {
  sampler.sample(p, normal, undefined, uv);
  xyz(p);
  for (const n of normal.toArray()) at = output.writeInt8(Math.round(n * 127), at);
  const pixel = (texel(uv.y, info.height) * info.width + texel(uv.x, info.width)) * 3;
  for (let j = 0; j < 3; ++j) output[at++] = data[pixel+j];
  for (let j = 0; j < 4; ++j) output[at++] = Math.round(random() * 255);
}
if (at !== output.length) throw new Error('Unexpected geometry length');
writeFileSync('assets/alopex-fox.bin', output);
console.log(positions.length, 'vertices,', faces.length/3, 'triangles,', wires.length, 'edges,', count, 'particles');
