// Runs the N-API shell against files written by the real vect-or-generate vector writer.
// Build first: cargo build -p vect-engine-napi. VECT_GENERATE_DIR points at a checkout with core/v4/vec.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const library = { win32: 'vect_engine_napi.dll', darwin: 'libvect_engine_napi.dylib' }[process.platform] ?? 'libvect_engine_napi.so';
// WHY dlopen: cargo names the file as a system library, so require() would not load it as an addon.
const addon = { exports: {} };
process.dlopen(addon, process.env.VECT_ENGINE_NAPI ?? path.join(here, '../../../target/debug', library));
const { Engine } = addon.exports;

const generate = process.env.VECT_GENERATE_DIR ?? 'C:/tmp/wt-gen-v4export';
const { buildVec } = await import(pathToFileURL(path.join(generate, 'core/v4/vec/vecWriter.mjs')).href);

const model = { id: 'test-model', spaceId: 'test', revision: 'r1', dimensions: 3, prefixes: { query: 'query: ', passage: 'passage: ' } };
const template = { id: 'name', version: '1', fields: ['name'] };
const fingerprint = { revision: 'r1', pooling: 'mean', normalize: true, metric: 'cosine', prefix: 'query: ', dim: 3, dtype: 'q8' };

async function makePackage(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vect-engine-napi-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const manifest = {
    format: 'vect-dictionary', formatVersion: '4.0',
    package: { '@id': 'ex', label: 'Example', version: '0.1', license: 'CC0', email: 'sample@example.com' },
    lexicons: [{ lexicon: { ref: 'ex', version: '0.1' }, file: 'ex.wn.json' }], sources: [], distribution: 'shareable',
  };
  fs.writeFileSync(path.join(dir, 'manifest.json'), JSON.stringify(manifest));
  const vectors = [[1, 0, 0], [0, 1, 0], [0.6, 0.8, 0]];
  const vec = await buildVec({
    built: vectors.map((_, i) => ({ ref: `s${i}`, name: `item ${i}` })), model, template, embed: async () => vectors,
  });
  fs.writeFileSync(path.join(dir, `ex.${vec.space}.vec.json`), JSON.stringify(vec.json));
  fs.writeFileSync(path.join(dir, `ex.${vec.space}.vec.safetensors`), vec.safetensors);
  return dir;
}

const close = (a, b) => assert.ok(Math.abs(a - b) < 1e-6, `${a} is not ${b}`);

test('open, spaces, load, search', async (t) => {
  const dir = await makePackage(t);
  const engine = new Engine();
  const opened = await engine.openPackage(dir);
  assert.equal(opened.manifest.formatVersion, '4.0');
  assert.deepEqual(opened.unknownFields, []);
  const [space] = await engine.spaces(dir);
  assert.equal(space.space, 'test');
  assert.equal(space.count, 3);
  // the files of the real writer hold no field the engine does not know
  assert.deepEqual(space.unknownFields, []);
  assert.equal(space.roles.query, 'query: ');
  assert.equal(await engine.loadVectors(dir, 'test'), 3);
  const [first, second] = await engine.searchSpace(
    'test', { fingerprint, vectors: [new Float32Array([2, 0, 0]), new Float32Array([0, 1, 0])] },
    { topK: 2, refs: ['s1', 'missing'] },
  );
  assert.deepEqual(first.hits.map((h) => h.ref), ['s0', 's2']);
  assert.deepEqual(second.hits.map((h) => h.ref), ['s1', 's2']);
  close(first.refs[0], 0);
  assert.equal(first.refs[1], null);
  close(first.mean, 1.6 / 3);
  assert.equal(first.count, 3);
});

test('loadGraph and checkGround name unknown fields', async (t) => {
  const dir = await makePackage(t);
  fs.writeFileSync(path.join(dir, 'graph.json'), '{"edges":[{"from":"a","to":"b","relType":"r","weight":1}]}');
  const engine = new Engine();
  await engine.openPackage(dir);
  assert.deepEqual(engine.loadGraph(dir), { rows: 1, unknownFields: ['graph.json: edges[].weight'] });
  assert.deepEqual(engine.loadGround(dir), { available: false });
  assert.deepEqual(await engine.checkGround(dir), { lines: 0, unknownFields: [] });
  fs.writeFileSync(path.join(dir, 'ground.jsonl'), '{"sourceID":"s"}\n\n');
  assert.deepEqual(engine.loadGround(dir), { available: true });
  assert.deepEqual(await engine.checkGround(dir), { lines: 1, unknownFields: ['ground.jsonl: sourceID'] });
});

test('mixRows replaces rows and rowVectors gives them back', async () => {
  const engine = new Engine();
  const space = { space: 'mem', model: { id: 'm', revision: 'r1' }, dimensions: 2, storageDtype: 'float32', normalize: true,
    metric: 'cosine' };
  await engine.addSpace(space, ['a', 'b'], new Float32Array([1, 0, 0, 1]));
  const mix = { start: new Uint32Array([0, 2, 2]), to: new Uint32Array([0, 1]), weight: new Float32Array([0.6, 0.8]) };
  assert.equal(await engine.mixRows('mem', ['a', 'b'], mix), 1);
  const [a, b, none] = await engine.rowVectors('mem', ['a', 'b', 'none']);
  assert.ok(a instanceof Float32Array);
  assert.equal(a.length, 2);
  close(Math.hypot(a[0], a[1]), 1);
  close(a[0], 0.6);
  assert.deepEqual([...b], [0, 1]);
  assert.equal(none, null);
  await assert.rejects(engine.mixRows('mem', ['a', 'a'], mix), { code: 'InvalidArg' });
  await assert.rejects(engine.mixRows('mem', ['a'], mix), { code: 'InvalidArg' });
  await assert.rejects(engine.mixRows('none', ['a', 'b'], mix), { code: 'SpaceNotFound' });
  await assert.rejects(engine.rowVectors('none', ['a']), { code: 'SpaceNotFound' });
});

test('addSpace needs no package', async () => {
  const engine = new Engine();
  const space = { space: 'mem', model: { id: 'm', revision: 'r1' }, dimensions: 3, storageDtype: 'float32', normalize: true,
    metric: 'cosine', pooling: 'mean', roles: { query: 'query: ', passage: '' } };
  assert.equal(await engine.addSpace(space, ['a', 'b'], new Float32Array([1, 0, 0, 0, 1, 0])), 2);
  const [found] = await engine.searchSpace('mem', { fingerprint, vectors: [new Float32Array([0, 1, 0])] }, { topK: 1 });
  assert.deepEqual(found.hits.map((h) => h.ref), ['b']);
});

test('errors reject with a code', async (t) => {
  const dir = await makePackage(t);
  const engine = new Engine();
  await assert.rejects(engine.openPackage(''), { code: 'InvalidPath' });
  await assert.rejects(engine.loadVectors(dir, 'test'), { code: 'PackageNotOpened' });
  await engine.openPackage(dir);
  await assert.rejects(engine.loadVectors(dir, 'none'), { code: 'SpaceNotFound' });
  await assert.rejects(engine.addSpace({}, [], new Float32Array(0)), { code: 'InvalidArg' });
  for (const topK of [-1, 1.5, NaN, Infinity]) {
    await assert.rejects(engine.searchSpace('test', { fingerprint, vectors: [new Float32Array([1, 0, 0])] }, { topK }),
      { code: 'InvalidArg' }, `topK ${topK}`);
  }
  fs.writeFileSync(path.join(dir, 'manifest.json'), '{"format":"vect-dictionary","formatVersion":"5.0"}');
  await assert.rejects(engine.openPackage(dir), { code: 'UnknownFormat' });
});
