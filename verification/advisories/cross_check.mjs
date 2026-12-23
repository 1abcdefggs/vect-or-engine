// Cross-checks a RAW advisory file against the crates locked in Cargo.lock.
// For each advisory entry whose crate name is in Cargo.lock, tests every locked version
// against the entry's vulnerable_version_range and reports AFFECTED or not affected.
//
// Usage:  node verification/advisories/cross_check.mjs <RAW_*.json> [path/to/Cargo.lock]
// Limits: matches crate names exactly; understands ranges built from <, <=, >, >=, = joined by ", ".
//         This is a reference check, not a replacement for `cargo audit` (RustSec database).

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const rawPath = process.argv[2];
if (!rawPath) {
  console.error('usage: node cross_check.mjs <RAW_*.json> [Cargo.lock]');
  process.exit(2);
}
const lockPath = process.argv[3] ?? path.resolve(here, '..', '..', 'Cargo.lock');

const advisories = JSON.parse(fs.readFileSync(rawPath, 'utf8'));
const lock = fs.readFileSync(lockPath, 'utf8');

// Cargo.lock may use CRLF on Windows.
const locked = new Map();
for (const m of lock.matchAll(/\[\[package\]\]\r?\nname = "([^"]+)"\r?\nversion = "([^"]+)"/g)) {
  if (!locked.has(m[1])) locked.set(m[1], []);
  locked.get(m[1]).push(m[2]);
}

function parseVersion(v) {
  const [core, pre] = v.split('-', 2);
  return { nums: core.split('.').map((n) => parseInt(n, 10) || 0), pre: pre ?? null };
}
function compare(a, b) {
  const x = parseVersion(a), y = parseVersion(b);
  for (let i = 0; i < Math.max(x.nums.length, y.nums.length); i++) {
    const d = (x.nums[i] ?? 0) - (y.nums[i] ?? 0);
    if (d !== 0) return d < 0 ? -1 : 1;
  }
  if (x.pre && !y.pre) return -1; // a pre-release sorts before its release
  if (!x.pre && y.pre) return 1;
  return 0;
}
function inRange(version, range) {
  return range.split(',').every((part) => {
    const m = part.trim().match(/^(<=|>=|<|>|=)\s*(\S+)$/);
    if (!m) throw new Error(`unsupported range: ${range}`);
    const c = compare(version, m[2]);
    return { '<': c < 0, '<=': c <= 0, '>': c > 0, '>=': c >= 0, '=': c === 0 }[m[1]];
  });
}

const rows = [];
for (const adv of advisories) {
  for (const v of adv.vulnerabilities ?? []) {
    const name = v.package?.name;
    if (!name || !locked.has(name)) continue;
    for (const version of locked.get(name)) {
      rows.push({
        id: adv.ghsa_id,
        cve: adv.cve_id ?? null,
        crate: name,
        locked: version,
        vulnerableRange: v.vulnerable_version_range,
        firstPatched: v.first_patched_version ?? null,
        affected: inRange(version, v.vulnerable_version_range),
        summary: adv.summary,
      });
    }
  }
}

const result = {
  rawFile: path.basename(rawPath),
  advisories: advisories.length,
  lockedPackages: [...locked.values()].reduce((n, vs) => n + vs.length, 0),
  nameMatches: rows.length,
  affected: rows.filter((r) => r.affected).length,
  rows,
};
const outPath = path.join(here, path.basename(rawPath).replace(/^RAW_/, 'cross_check_').replace(/\.json$/, '.result.json'));
fs.writeFileSync(outPath, JSON.stringify(result, null, 2) + '\n');
for (const r of rows) {
  console.log(`${r.affected ? 'AFFECTED    ' : 'not affected'}  ${r.id}  ${r.crate} ${r.locked}  range=[${r.vulnerableRange}]  fixed=${r.firstPatched}`);
}
console.log(`\nadvisories=${result.advisories} lockedPackages=${result.lockedPackages} nameMatches=${result.nameMatches} affected=${result.affected}`);
console.log(`written: ${path.relative(process.cwd(), outPath)}`);
process.exit(result.affected > 0 ? 1 : 0);
