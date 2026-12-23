// Runs the N-API shell against files written by the real vect-or-generate vector writer.
// Build first: cargo build -p vect-engine-napi. VECT_GENERATE_DIR points at a checkout with core/v4/vec.
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const library = { win32: 'vect_engine_napi.dll', darwin: 'libvect_engine_napi.dylib' }[process.platform] ?? 'libvect_engine_napi.so';
// WHY dlopen: cargo names the file as a system library, so require() would not load it as an addon.
const addon = { exports: {} };
const addonPath = process.env.VECT_ENGINE_NAPI ?? path.join(here, '../../../target/debug', library);
process.dlopen(addon, addonPath);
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

test('a BigInt in a description is an error, not the end of the process', () => {
  // WHY a child process: before the fix the call aborted the process, which would take the other tests with it
  const script = `
    const assert = require('node:assert/strict');
    const addon = { exports: {} };
    process.dlopen(addon, process.argv[1]);
    const engine = new addon.exports.Engine();
    assert.throws(() => engine.addSpace({ space: 1n }, [], new Float32Array(0)), Error);
    assert.throws(() => engine.searchSpace('s', { fingerprint: { dim: 3n }, vectors: [] }, { topK: 1 }), Error);
    process.stdout.write('alive');
  `;
  const child = spawnSync(process.execPath, ['-e', script, addonPath], { encoding: 'utf8' });
  assert.equal(child.stdout, 'alive', child.stderr);
  assert.equal(child.status, 0);
});

test('large integers come back as numbers from openPackage and kbInfo', async (t) => {
  const dir = await makePackage(t);
  const file = path.join(dir, 'manifest.json');
  const manifest = JSON.parse(fs.readFileSync(file, 'utf8'));
  manifest.sources = [{ id: 's', meta: {}, original: { importSettings: { at: 1766450000000 } } }];
  fs.writeFileSync(file, JSON.stringify(manifest));
  const engine = new Engine();
  const opened = await engine.openPackage(dir);
  for (const info of [opened, engine.kbInfo()]) assert.equal(info.manifest.sources[0].original.importSettings.at, 1766450000000);
});

test('another folder than the opened one is refused with a code', async (t) => {
  const dir = await makePackage(t);
  const other = await makePackage(t);
  const engine = new Engine();
  await engine.openPackage(dir);
  const code = { code: 'FolderMismatch' };
  await assert.rejects(engine.spaces(other), code);
  await assert.rejects(engine.loadVectors(other, 'test'), code);
  await assert.rejects(engine.checkGround(other), code);
  assert.throws(() => engine.loadGraph(other), code);
  assert.throws(() => engine.loadGround(other), code);
  assert.equal((await engine.spaces(dir + path.sep)).length, 1);
});

test('of overlapping openPackage calls the last one wins', async (t) => {
  const first = await makePackage(t);
  const second = await makePackage(t);
  const engine = new Engine();
  const [a, b] = await Promise.allSettled([engine.openPackage(first), engine.openPackage(second)]);
  assert.equal(b.status, 'fulfilled');
  if (a.status === 'rejected') assert.equal(a.reason.code, 'PackageChanged');
  assert.equal(await engine.loadVectors(second, 'test'), 3);
  await assert.rejects(engine.loadVectors(first, 'test'), { code: 'FolderMismatch' });
});

test('an argument of the wrong type throws at once with a code of napi', () => {
  const engine = new Engine();
  assert.throws(() => engine.spaces(1), { code: 'StringExpected' });
  assert.throws(() => engine.addSpace({}, [], [1]), { code: 'InvalidArg' });
});
