// Fetches the GitHub Advisory Database entries for the Rust ecosystem and saves the
// unmodified API objects as one JSON array.
//
// Query (same as the web list the owner reviewed, pages 1-9):
//   https://github.com/advisories?query=type%3Areviewed+ecosystem%3Arust+severity%3Acritical
// REST equivalent: GET /advisories?ecosystem=rust&severity=critical&type=reviewed
//
// Usage:  node verification/advisories/fetch_advisories.mjs [severity]
//   severity: critical (default) | high | medium | low
// Needs the GitHub CLI (`gh`) logged in. Output (next to this script):
//   RAW_github_advisories_rust_<severity>_reviewed_<YYYY-MM-DD>.json   raw objects, not edited
//   RAW_github_advisories_rust_<severity>_reviewed_<YYYY-MM-DD>.manifest.json   query, time, count, sha256

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const severity = process.argv[2] ?? 'critical';
if (!['critical', 'high', 'medium', 'low'].includes(severity)) {
  console.error(`unknown severity: ${severity}`);
  process.exit(2);
}

const endpoint = `/advisories?ecosystem=rust&severity=${severity}&type=reviewed&per_page=100`;
const out = execFileSync(
  'gh',
  ['api', '--paginate', '-H', 'Accept: application/vnd.github+json', endpoint],
  { encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 },
);

// `gh api --paginate` prints one JSON array per page back to back; join them.
const advisories = JSON.parse(out.replace(/\]\s*\[/g, ',').trim());
if (!Array.isArray(advisories)) throw new Error('unexpected response shape');

const fetchedAt = new Date();
const day = fetchedAt.toISOString().slice(0, 10);
const base = `RAW_github_advisories_rust_${severity}_reviewed_${day}`;
const body = JSON.stringify(advisories);
fs.writeFileSync(path.join(here, `${base}.json`), body);

const dates = advisories.map((a) => a.published_at).filter(Boolean).sort();
const manifest = {
  source: 'GitHub Advisory Database (REST API)',
  endpoint,
  webQuery: `https://github.com/advisories?query=type%3Areviewed+ecosystem%3Arust+severity%3A${severity}`,
  fetchedAt: fetchedAt.toISOString(),
  advisoryCount: advisories.length,
  publishedFirst: dates[0] ?? null,
  publishedLast: dates[dates.length - 1] ?? null,
  rawFile: `${base}.json`,
  sha256: createHash('sha256').update(body).digest('hex'),
};
fs.writeFileSync(path.join(here, `${base}.manifest.json`), JSON.stringify(manifest, null, 2) + '\n');
console.log(JSON.stringify(manifest, null, 2));
