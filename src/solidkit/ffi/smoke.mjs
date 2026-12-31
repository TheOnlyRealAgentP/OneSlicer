// Builds the same part as smoke.cpp in WebAssembly and prints its fingerprint. usage: node smoke.mjs solidkit_c.wasm
import { readFileSync } from 'node:fs';
const { instance } = await WebAssembly.instantiate(readFileSync(process.argv[2]), {});
const k = instance.exports;
const page = k.memory.grow(1) * 65536;   // a bit of room for numbers that goes in and out
const matrix = m => { new Float64Array(k.memory.buffer, page, 12).set(m); return page; };
const part = k.sk_cut(k.sk_box(40, 20, 5, 1, 0), k.sk_transformed(k.sk_cylinder(3, 9, 0, 0, 2, 0), matrix([1, 0, 0, 10, 0, 1, 0, 10, 0, 0, 1, -1]), 0), 0, 0);
const turned = k.sk_transformed(part, matrix([0.36, 0.48, -0.8, 1, -0.8, 0.6, 0, 2, 0.48, 0.64, 0.6, 3]), 0);
const mix = k.sk_join(turned, k.sk_ball(7, 0.002, 2, 5, 0), 0, 0);
const list = l => { new Uint32Array(k.memory.buffer, page, l.length).set(l); return page; };
const soft = k.sk_round_edges(turned, list([...Array(14).keys()]), 14, 1, 0, 0, 7, 0);
new Float64Array(k.memory.buffer, page, 3).fill(0);
const below = k.sk_find_face(soft, 1, 0, 0, page);
const cup = k.sk_hollow(soft, list([below]), 1, 0.75, 8, 0);
if (!soft || !cup) throw new Error('rounding or hollowing failed');
const bytes = k.sk_save(k.sk_join(mix, cup, 0, 0));
const data = k.sk_bytes_get(bytes, page);
const length = new Uint32Array(k.memory.buffer, page, 1)[0];
let hash = 2166136261;
for (const b of new Uint8Array(k.memory.buffer, data, length)) hash = Math.imul(hash ^ b, 16777619) >>> 0;
console.log(`fingerprint ${length} ${hash.toString(16).padStart(8, '0')}`);
