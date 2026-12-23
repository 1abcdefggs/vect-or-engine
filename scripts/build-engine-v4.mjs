// Builds the engine-v4 N-API shell in release and puts it at the package root.
// Usage: npm run build:engine-v4

import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

// WHY this exact name: VectOrEdit loads this file from the package root.
const OUTPUT = 'vect-engine-v4.win32-x64-msvc.node';
// WHY an explicit target: the output name promises win32-x64-msvc, whatever the host default is.
const TARGET = 'x86_64-pc-windows-msvc';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

// WHY JSON messages: cargo reports where the library landed, so CARGO_TARGET_DIR keeps working.
// WHY --locked: a release build must use the committed engine-v4 lockfile.
const messages = execFileSync('cargo', [
  'build', '--release', '--locked', '--target', TARGET,
  '--manifest-path', path.join(root, 'engine-v4', 'Cargo.toml'), '-p', 'vect-engine-napi',
  '--message-format=json-render-diagnostics',
], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 64 * 1024 * 1024 });

const library = messages
  .split('\n')
  .filter((line) => line.startsWith('{'))
  .map((line) => JSON.parse(line))
  .filter((m) => m.reason === 'compiler-artifact' && m.target.name === 'vect_engine_napi')
  .flatMap((m) => m.filenames)
  .find((f) => f.endsWith('.dll'));
if (!library) throw new Error('build-engine-v4: cargo reported no vect_engine_napi.dll');

// WHY the package root: "files" already ships *.node from there, and .gitignore already ignores it.
fs.copyFileSync(library, path.join(root, OUTPUT));
console.log(`[build-engine-v4] ${OUTPUT}`);
