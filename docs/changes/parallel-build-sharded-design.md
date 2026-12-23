# engine:parallel-build-sharded-design

Change-log row: R2 (`docs/changes/v0.4.0.csv`). Follows `parallel-build-deferred.md` (owner decision 2026-11-06: not in 0.4.0, done separately, opt-in, default sequential). Status: design, measurement plan and two prototype runs (2026-11-06 and 2026-11-07); the result is inconclusive, see "All ratios at 10,000 items". No code under `src/` is changed by this note.

## Facts from the code (origin/main 3420f38, 0.3.14)

- `HnswIndex::build_from_matrix` (`src/hnsw_index.rs`) inserts rows `0..len` one by one with `link(id)`. Layers come from the xorshift `rng_state`, so the same matrix and parameters give the same graph (`r2_two_builds_equal`)
- Node `i` is row `i` of one shared `Arc<VectorMatrix>` (`src/matrix.rs`: `row(i)`, `len()`, no sub-range view)
- `KnowledgeStore` holds `hnsw: Option<HnswIndex>`. `index_job()` hands the matrix to a build, `install_index()` stores the result, `search` uses the index only when `items.len() >= exact_limit`
- `EXACT_SCAN_MAX_ITEMS = 10_000` (`src/knowledge_store.rs:172`, owner decision 2026-11-06): an index exists only from 10,000 items
- The search side keeps a thread-local epoch visited array (C3). A parallel builder must not share it between threads
- `rayon` is already a dependency (store scan)

## Correction to the handoff memo

The handoff memo says an index is built "only from 2,000 items up". The code and `threshold_parallel_2026-11-06.md` say 10,000 (the 2,000 figure belongs to the earlier `threshold_decision_2026-11-06.md`). All figures below use 10,000.

## Measured baselines (kept side by side, runs differ because the PC is shared)

| source | shape | N | sequential build s | HNSW recall@10 | HNSW p50 us (1 thread) |
| :--- | :--- | ---: | ---: | ---: | ---: |
| `verification/c2/threshold_parallel_2026-11-06.md` | uniform | 1,000 | 1.4 | 0.9785 | 277 |
| same | uniform | 2,000 | 5.3 | 0.8885 | 514 |
| same | uniform | 5,000 | 17.4 | 0.6620 | 565 |
| same | uniform | 10,000 | 30.8 | 0.4830 | 606 |
| same | clustered | 1,000 | 0.8 | 1.0000 | 170 |
| same | clustered | 10,000 | 15.8 | 1.0000 | 198 |
| handoff memo (from `verification/c3/c3_before_after_2026-11-06.md`) | clustered | 10,000 | 11 | n/a | n/a |
| same | uniform | 10,000 | 23 | n/a | n/a |
| same | clustered | 50,000 | 79 | n/a | n/a |
| same | uniform | 50,000 | 137 | n/a | n/a |

Exact scan on all cores (the alternative below the threshold): 760 us at 10,000 uniform, 817 us clustered.

## Why sharding is not only "the same build on more cores"

- Build time grows faster than linearly with N: uniform 1,000 takes 1.4 s, 10,000 takes 30.8 s (22 times for 10 times the items). S shards of N/S items therefore cost much less in total work than one graph of N, before any parallelism
- Recall falls as N grows on uniform data (0.98 at 1,000, 0.48 at 10,000). Smaller shards sit in the better region, so merged recall can be higher than the single graph's. The acceptance rule "within 0.02 of the sequential build" must be read as "not lower by more than 0.02", and recall against the exact scan should be reported as well
- Search cost goes the other way: every shard is searched, so work grows with S. At 10,000 uniform one graph answers in about 0.6 ms on one thread, and the exact scan on all cores in 0.76 ms. With S = 8 and shards searched one after another, the HNSW advantage over the exact scan can disappear. Searching shards on the pool (parallel queries) changes the latency but takes cores from the UI during a search
- The acceptance limit "search p50 not worse than 1.5 times the sequential index" is the binding constraint. It decides S, and it may decide that sharding does not pay at 10,000

## Design

### Shape

- `ShardedHnsw { shards: Vec<Shard> }`, `Shard { offset: usize, index: HnswIndex }`. Shard `k` covers rows `[offset_k, offset_k + len_k)`. A global id is `offset + local id`
- `S` is a build option. `S = 1` is exactly today's `HnswIndex`; the sequential path stays the default and its code and `r2_two_builds_equal` are not touched
- Each shard is built with the existing sequential code from the fixed initial `rng_state`, so a shard is deterministic and does not depend on thread timing. No locks. The result depends on `S` and the matrix only, not on the number of threads

### Matrix access (open point)

`HnswIndex` assumes node `i` is row `i` of its matrix. Two ways to give a shard its rows:

- Copy the shard's rows into its own `VectorMatrix` (simple, build-time memory about 2 times the matrix, 10,000 x 384 x 4 B = 15 MB, so cheap at the sizes that matter)
- Add an offset to `HnswIndex` (no copy, but touches `row()` calls in the hot path)

Start with the copy: it leaves the sequential code unchanged. Revisit only if memory matters at 50,000+ items.

### Search and merge

- Search every shard with the same `ef`, map local ids to global ids, merge to the top-k by score
- Ties by global id, so the order is stable (R1 rule: ascending distance, ties by node id)
- Query normalisation stays in the store, as today

### Build pool

- Opt-in only, for example `buildIndex({ parallel: true })`; the sequential build remains the default
- A dedicated rayon pool with `cores - 1` threads, so one core stays free for the UI. Build one shard per task
- Build keeps running off the engine lock on a blocking thread (P1)

### Where it plugs in

- `KnowledgeStore.hnsw: Option<HnswIndex>` becomes an enum or a trait object over {single, sharded}. `index_job().build()` returns the chosen kind; `install_index` and `search` handle both
- To check before coding: whether the phase D cache (`feat: atomic cache with a header`) stores the graph or only vectors. If it stores the graph, the sharded form needs its own layout or must be rebuilt on load

## Measurement plan

Run sequentially on an otherwise idle machine, three runs per row, report the median and the spread.

| axis | values |
| :--- | :--- |
| N | 10,000, 20,000, 50,000 |
| shape | uniform, clustered |
| S | 1 (baseline), 2, 4, 8 |
| search | shards one after another; shards on the pool |

For each row record: wall-clock build s, sum of per-shard build s, recall@10 against the exact scan (`KnowledgeStore::linear_search`), search p50 and p99 us, peak extra memory.

Pass rule at 10,000 items on 8 logical CPUs (from the handoff memo):

- build at least 3 times faster than S = 1
- recall not lower than the sequential build by more than 0.02 (also report the absolute recall against exact)
- search p50 at most 1.5 times the sequential index

Tools: `cargo run --release --example bench -- --sizes 10000 --ef-search N`, `examples/threshold.rs`, `verification/recall/reproduce.ps1`. A prototype needs a new example (for example `examples/shards.rs`) so the existing ones stay unchanged.

## Order of work

1. Re-measure the S = 1 baselines on the current machine (the table above comes from different runs)
2. Prototype `ShardedHnsw` behind an example only, no change to `KnowledgeStore`
3. Measure the grid, write the result next to `verification/c3/`
4. If the pass rule holds, wire it into `KnowledgeStore` and the N-API option; add a proof test (deterministic for a given S) and set the R2 row to point at it
5. If it fails, record the numbers and the fallback (concurrent insertion with a lock per node, layers drawn up front, first ~1,000 nodes inserted sequentially, one shared neighbour-choice function) as the next candidate

## Constraints

- One session per checkout. This work uses branch `perf/parallel-build-shards` from origin/main in its own worktree
- Commits only after the owner approves. The CSV row R2 changes together with an existing proof test name
- C: drive is tight (5.6 GB free on 2026-11-06). Build with `CARGO_PROFILE_*_DEBUG=0` and `CARGO_INCREMENTAL=0`, keep at least 1.5 GB free, delete the target directory when done
- `docs/` is ignored by `.gitignore`; tracked files under `docs/changes/` were added with `git add -f`. This note needs `git add -f` as well

## Open questions for the owner

- May the pass rule read recall as "not lower by more than 0.02", given that sharding can raise it?
- If sharding fails only on search latency, is a build-only use acceptable (build shards in parallel, then merge them into one graph)? That is a different design and is not covered here

## Result of the prototype run (2026-11-06, `examples/shards.rs`)

8 logical CPUs, build and search pool of 7 threads, 200 queries, median of 3 runs. The machine was shared and noisy (for example uniform 10,000 S = 8: wall 10.7 s against a sum of 55.9 s). Recall is against the exact scan. "seq" searches the shards one after another, "pool" searches them on the pool.

| shape | N | S | build wall s | build sum s | recall@10 | seq p50 us | seq p99 us | pool p50 us | pool p99 us |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| uniform | 10000 | 1 | 20.3 | 20.3 | 0.4695 | 406 | 2644 | 436 | 2928 |
| uniform | 10000 | 2 | 11.1 | 22.2 | 0.6755 | 952 | 1231 | 634 | 989 |
| uniform | 10000 | 4 | 8.4 | 33.2 | 0.8440 | 2120 | 3496 | 1050 | 2070 |
| uniform | 10000 | 8 | 10.7 | 55.9 | 0.9770 | 5637 | 15552 | 2462 | 51561 |
| uniform | 20000 | 1 | 84.6 | 84.6 | 0.3330 | 635 | 1124 | 661 | 1244 |
| uniform | 20000 | 2 | 30.1 | 60.1 | 0.5120 | 1190 | 1758 | 778 | 1282 |
| uniform | 20000 | 4 | 18.1 | 72.1 | 0.6925 | 2304 | 3613 | 1136 | 1936 |
| uniform | 20000 | 8 | 15.4 | 85.7 | 0.8710 | 3007 | 4521 | 1306 | 2304 |
| clustered | 10000 | 1 | 11.1 | 11.1 | 1.0000 | 147 | 220 | 155 | 271 |
| clustered | 10000 | 2 | 5.9 | 11.8 | 1.0000 | 354 | 581 | 315 | 551 |
| clustered | 10000 | 4 | 4.8 | 19.1 | 1.0000 | 967 | 1651 | 498 | 1487 |
| clustered | 10000 | 8 | 2.8 | 14.5 | 1.0000 | 1340 | 1796 | 613 | 837 |
| clustered | 20000 | 1 | 19.8 | 19.8 | 0.9990 | 155 | 222 | 157 | 264 |
| clustered | 20000 | 2 | 13.4 | 26.8 | 1.0000 | 356 | 667 | 308 | 514 |
| clustered | 20000 | 4 | 11.1 | 44.2 | 1.0000 | 767 | 1362 | 418 | 1003 |
| clustered | 20000 | 8 | 9.1 | 49.5 | 1.0000 | 1329 | 2235 | 600 | 923 |

### Reading against the pass rule (10,000 items)

| shape | best build speed-up (S = 1 wall / S wall) | recall vs S = 1 | search p50 vs S = 1 (seq / pool at that S) | verdict |
| :--- | :--- | :--- | :--- | :--- |
| uniform | 2.4x at S = 4, 1.9x at S = 8 | higher: 0.47 to 0.84 (S = 4) and 0.98 (S = 8) | S = 4: 5.2x / 2.6x. S = 8: 13.9x / 5.6x | fails build and search |
| clustered | 4.0x at S = 8 | equal, 1.0000 | S = 8: 9.1x / 3.9x | build passes, search fails |

- The search limit (p50 at most 1.5 times the sequential index) fails in every row of this run except uniform S = 2 on the pool (1.45x). Every shard is searched, so the work grows with S, as the design predicted. Pooling halves the latency but not enough
- Sharding raises uniform recall a lot (smaller graphs sit in the better recall region). That gain comes from searching S graphs with the same ef, so it is also a cost, not a free improvement
- Build speed-up is below 3x on uniform because per-shard build time stays high on a shared machine and the pool contends with other load. Not a clean measurement; repeat on an idle machine before concluding
- 20,000 items: uniform S = 8 builds 5.5x faster (84.6 s to 15.4 s) and clustered S = 8 2.2x, with the same search penalty

### Conclusion

In this run no S meets the whole acceptance rule at 10,000 items: at S = 8 search latency is 4 to 14 times worse, and uniform S = 2 passes on search but not on build speed. By the design's own fallback order, the next candidates are the build-only merge (build shards in parallel, join into one graph) or the concurrent insertion with a lock per node. Owner decision needed on which to prototype.

### Second run (2026-11-07), kept beside the first

Same program and parameters, rebuilt `target`. CPU load was about 21% at the start (VS Code and Chrome were still open, so not fully idle). Recall is identical to the first run in every row (the build is deterministic); only the timings differ.

| shape | N | S | build wall s | build sum s | recall@10 | seq p50 us | seq p99 us | pool p50 us | pool p99 us |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| uniform | 10000 | 1 | 41.2 | 41.1 | 0.4695 | 673 | 1241 | 718 | 1452 |
| uniform | 10000 | 2 | 19.6 | 39.1 | 0.6755 | 1429 | 2480 | 880 | 1915 |
| uniform | 10000 | 4 | 10.9 | 43.6 | 0.8440 | 2079 | 3648 | 1026 | 2249 |
| uniform | 10000 | 8 | 7.2 | 37.8 | 0.9770 | 2533 | 3822 | 1108 | 1677 |
| uniform | 20000 | 1 | 95.3 | 95.3 | 0.3330 | 857 | 1396 | 950 | 1628 |
| uniform | 20000 | 2 | 57.3 | 114.5 | 0.5120 | 1844 | 2870 | 1187 | 2212 |
| uniform | 20000 | 4 | 29.3 | 114.6 | 0.6925 | 3374 | 5373 | 1462 | 3812 |
| uniform | 20000 | 8 | 24.9 | 138.5 | 0.8710 | 3832 | 5251 | 1550 | 2598 |
| clustered | 10000 | 1 | 10.7 | 10.7 | 1.0000 | 148 | 237 | 148 | 280 |
| clustered | 10000 | 2 | 9.5 | 18.9 | 1.0000 | 617 | 1075 | 488 | 1208 |
| clustered | 10000 | 4 | 5.9 | 23.0 | 1.0000 | 1184 | 1963 | 584 | 1000 |
| clustered | 10000 | 8 | 4.6 | 22.8 | 1.0000 | 1857 | 2760 | 876 | 1256 |
| clustered | 20000 | 1 | 23.4 | 23.4 | 0.9990 | 175 | 268 | 173 | 327 |
| clustered | 20000 | 2 | 16.2 | 32.3 | 1.0000 | 395 | 718 | 384 | 538 |
| clustered | 20000 | 4 | 10.7 | 42.8 | 1.0000 | 800 | 1216 | 456 | 739 |
| clustered | 20000 | 8 | 8.8 | 46.7 | 1.0000 | 1415 | 1971 | 637 | 923 |

| check (10,000 items) | run 1 | run 2 |
| :--- | :--- | :--- |
| uniform S = 1 build s | 20.3 | 41.2 |
| uniform build speed-up at S = 8 (S = 1 wall / S = 8 wall) | 1.9x | 5.7x |
| uniform search p50, S = 8, seq / pool, against S = 1 | 13.9x / 5.6x | 3.8x / 1.5x |
| clustered build speed-up at S = 8 | 4.0x | 2.3x |
| clustered search p50, S = 8, seq / pool, against S = 1 | 9.1x / 3.9x | 12.5x / 5.9x |

- The same S = 1 build took 20.3 s and 41.2 s on the same data, so wall-clock times on this PC swing by a factor of two between runs. Build speed-up ratios cannot be trusted to better than that
- Search p50 against S = 1, uniform: seq is above 1.5x for every S; the pool is within the limit at S = 2 (1.23x) and S = 4 (1.43x) and just above it at S = 8 (1.54x). Clustered is above the limit for every S
- The build-time claim needs a quiet machine (nothing else running, not just a low load average) to be settled

### All ratios at 10,000 items (added 2026-12-23)

Computed from the two tables above; nothing was measured again. Build is S = 1 wall / S wall (rule: at least 3x). Search is p50 against S = 1 in the same mode (rule: at most 1.5x).

| shape | S | run 1 build | run 1 search seq | run 1 search pool | run 2 build | run 2 search seq | run 2 search pool |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| uniform | 2 | 1.83x | 2.34x | 1.45x | 2.10x | 2.12x | 1.23x |
| uniform | 4 | 2.42x | 5.22x | 2.41x | 3.78x | 3.09x | 1.43x |
| uniform | 8 | 1.90x | 13.88x | 5.65x | 5.72x | 3.76x | 1.54x |
| clustered | 2 | 1.88x | 2.41x | 2.03x | 1.13x | 4.17x | 3.30x |
| clustered | 4 | 2.31x | 6.58x | 3.21x | 1.81x | 8.00x | 3.95x |
| clustered | 8 | 3.96x | 9.12x | 3.95x | 2.33x | 12.55x | 5.92x |

- Correction: earlier wording of this note said that the search limit fails in every cell. That was wrong for uniform data on the pool at S = 2 (both runs) and S = 4 (run 2)
- Only uniform S = 4 on the pool in run 2 meets all three rules; the same cell fails on build and search in run 1
- Clustered data fails the search limit in every cell of both runs

### Status

Inconclusive. Sharding is neither accepted nor ruled out:

- Timings of the same build differ by a factor of two between runs
- The vectors are synthetic; no real dictionary was measured
- `ef` was the same for every S. Sharding raises uniform recall, so a lower `ef` per shard may reach the same recall in less time. This was not measured

Next measurement: a quiet machine, S = 1, 2 and 4, several values of `ef`, latency compared at equal recall.
