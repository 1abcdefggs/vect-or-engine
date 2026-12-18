# engine-v4 (skeleton, not wired into the root crate)

Skeleton of the 10LAYER v4 engine: types, empty functions and tests. It is an independent Cargo
workspace; the root `vect_or_engine` crate, its CI and its npm package are not changed by it.

- `crates/vect-engine-core`: pure Rust core. `Engine` is the only public surface.
- `crates/vect-engine-napi`: thin N-API shell (14 representative methods; the rest follow the same pattern).
- `spec/before.json`, `spec/after.json`: dictionary files vs engine entry points, before and after the proposal.
- `tools/check_pairing.py`: pairing check (Python and z3). Run: `python3 -I tools/check_pairing.py spec/after.json`
- `crates/vect-engine-core/tests/conformance.rs`: keeps `ENTRYPOINTS` and `spec/after.json` in step.

Test: `cd engine-v4 && cargo test`

## Provisional parts

The shapes of L7 (`guidance.json`), L9 (`template.json`) and L10 (`intent.json`) are undecided.
`rules`, `template`, `intent` and the entry points that depend on them return `Err(Provisional)`.
Where ranking lives (engine or Editor) is undecided too.

## Before integrating with the root crate

- Every path-taking N-API export must call `verify_safe_path` (`tests/repo_hygiene.rs`, S6); the `load_*`
  methods here take `dir: String` without it. Use `src/limits.rs` for size bounds.
- Every synchronous export must be wrapped in `catch_unwind` (S5); these are not yet.
- `EngineError` exists in both crates; unify them.
- Root API (`validateSync`, `loadKnowledgeBase`, `search(query, topK, ef)`, `buildIndex`, `kbInfo`) holds one global
  state with a fixed 384-dim assumption; v4 uses per-space search. Decide replace or coexist.
- napi features differ (root: `napi4, tokio_rt`; here: `napi8, async`). Loaders should become async tasks.
- Root CI does not build `engine-v4/`.
