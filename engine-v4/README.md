# engine-v4 (not part of the npm package yet)

Reads 10LAYER v4 dictionary packages and searches their vectors. Parts of the other layers are still stubs.
It is an independent Cargo workspace: the root `vect_or_engine` crate and its npm package are not changed by it,
and the root CI workflow has its own job for it.

- `crates/vect-engine-core`: pure Rust core. `Engine` is the only public surface.
- `crates/vect-engine-napi`: thin N-API shell. `openPackage`, `spaces`, `loadVectors`, `checkGround`, `addSpace`,
  `searchSpace`, `mixRows` and `rowVectors` return promises (types: `index.d.ts` there); the other methods are synchronous and the rest follow the same pattern.
- `spec/before.json`, `spec/after.json`: dictionary files vs engine entry points, before and after the proposal.
- `tools/check_pairing.py`: pairing check (Python and z3). Run: `python3 -I tools/check_pairing.py spec/after.json`
- `crates/vect-engine-core/tests/conformance.rs`: keeps `ENTRYPOINTS` and `spec/after.json` in step.

Test: `cd engine-v4 && cargo test`

N-API test (writes its package with the vector writer of a vect-or-generate checkout, `VECT_GENERATE_DIR`):
`cargo build -p vect-engine-napi && node --test crates/vect-engine-napi/test/vectors.test.mjs`

## Vectors

- `open_package` accepts `format: "vect-dictionary"` with `formatVersion: "4.<digits>"`.
- Fields the format does not list are accepted in `manifest.json`, `graph.json`, `ground.jsonl` and `*.vec.json`, and
  named in `unknown_fields` (N-API `unknownFields`) of `open_package`, `load_graph`, `spaces` and, for `ground.jsonl`, `check_ground`, so that
  a misspelt field name is seen. Wrong types, missing required fields and unknown values of closed lists are refused.
  `load_ground` only indexes the lines; `check_ground` parses all of them and is meant for tools and tests.
  The field tables are in `src/unknown.rs`; change them with the structs and the schemas.
- `spaces` lists `<id>.<space>.vec.json`; `load_vectors` reads one space into memory (no mmap, so Studio can replace
  the folder). `add_space` builds the same space from memory. A shared engine reads the space outside its lock
  (`vector_ticket`, `VectorSpace::from_dir`, `insert_space`); a load overtaken by `open_package` is refused.
- `search_space` is an exact scan (no index) and returns the hits, the similarity of given refs, and the mean and
  standard deviation over the space. The result does not depend on the number of threads.
- `mix_rows` replaces rows by weighted sums of rows, scaled to length 1 (the host passes the links as numbers), and
  `row_vectors` gives single rows back. A shared engine makes the sums outside its lock (`space`,
  `VectorSpace::mixed`, `replace_space`); searches see the old rows until the swap.
- Benchmark: `cargo run --release -p vect-engine-core --example scan_bench`

## Provisional parts

The shapes of L7 (`guidance.json`), L9 (`template.json`) and L10 (`intent.json`) are undecided.
`rules`, `template`, `intent` and the entry points that depend on them return `Err(Provisional)`.
Where ranking lives (engine or Editor) is undecided too.

## Before integrating with the root crate

- Every path-taking N-API export must call `verify_safe_path` (`tests/repo_hygiene.rs`, S6). `openPackage`, `spaces`
  and `loadVectors` apply a copy of the root N-API rule (empty and NUL refused); the other `load_*` methods take
  `dir: String` without it. Use `src/limits.rs` for size bounds.
- Every synchronous export must be wrapped in `catch_unwind` (S5); these are not yet.
- `EngineError` exists in both crates; unify them.
- Root API (`validateSync`, `loadKnowledgeBase`, `search(query, topK, ef)`, `buildIndex`, `kbInfo`) holds one global
  state with a fixed 384-dim assumption; v4 uses per-space search. Decide replace or coexist.
- napi features differ (root: `napi4, tokio_rt`; here: `napi8, async`). The loaders that are still synchronous should become async tasks.
