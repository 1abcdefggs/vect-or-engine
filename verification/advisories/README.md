# Rust advisory reference (GitHub Advisory Database)

Reference data for checking vect-or-engine dependencies and `unsafe` patterns against known Rust advisories.

| File | Role |
| :--- | :--- |
| `fetch_advisories.mjs` | Fetches advisories with `gh api --paginate` and saves the objects unmodified |
| `RAW_github_advisories_rust_critical_reviewed_2026-11-05.json` | Raw data: 217 advisories (ecosystem `rust`, severity `critical`, type `reviewed`), published 2021-07-12 to 2026-10-28 |
| `RAW_..._2026-11-05.manifest.json` | Query, fetch time, count, SHA-256 of the raw file |
| `cross_check.mjs` | Tests every crate locked in `Cargo.lock` against the advisory version ranges |
| `cross_check_..._2026-11-05.result.json` | Result of the cross-check run on 2026-11-05 |

## Reproduce

```bash
node verification/advisories/fetch_advisories.mjs critical
node verification/advisories/cross_check.mjs verification/advisories/RAW_github_advisories_rust_critical_reviewed_<date>.json
```

The second command exits 1 when a locked version falls in a vulnerable range.

## Result on 2026-11-05

- 217 advisories, 64 locked packages, 14 name matches (`smallvec`, `crossbeam-deque`, `rusqlite`)
- 0 affected: every locked version (`smallvec` 1.15.2, `crossbeam-deque` 0.8.7, `rusqlite` 0.31.0) is at or above the first patched version

## Result on 2026-12-23

Same raw file, checked against the `Cargo.lock` that updates `serde_json` to 1.0.157:

- Cross-check: 217 advisories, 64 locked packages, 14 name matches, 0 affected (`rusqlite` is now 0.41.1). The committed result file stays the 2026-11-05 run
- `cargo audit` 0.23.0 before the update: 3 vulnerabilities in `serde_json` 1.0.151 (RUSTSEC-2026-0649, RUSTSEC-2026-0650, RUSTSEC-2026-0659, all dated 2026-12-06) and 4 yanked crates
- `cargo audit` 0.23.0 after the update: none
- The cross-check could not report these three: the raw file was fetched a month before they were published

## Limits

- Only severity `critical`. Run the fetch script with `high`, `medium` or `low` for the rest
- Crate names are matched exactly
- This is a reference check. `cargo audit` (RustSec database) remains the proper dependency audit; it was not run on 2026-11-05
- The raw file is a snapshot. Re-fetching on another day produces a new dated file
- `cross_check.mjs` names its result after the raw file, so a re-run overwrites the committed result
