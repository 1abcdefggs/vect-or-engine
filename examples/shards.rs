//! Prototype of a sharded HNSW build (R2 design: docs/changes/parallel-build-sharded-design.md).
//! Measurement only: nothing here is used by the store.
//!
//!   cargo run --release --example shards -- [--sizes 10000,20000] [--shards 1,2,4,8] [--queries 200] [--runs 3]
//!
//! For each shape, N and S it prints the median over runs of: wall-clock build s (shards built on a
//! pool of cores-1 threads), sum of per-shard build s, recall@10 against the exact scan, and search
//! p50 / p99 us with the shards searched one after another and on the pool.

use std::sync::Arc;
use std::time::Instant;

use rayon::prelude::*;
use vect_or_engine::hnsw_index::{default_ef, HnswIndex, HnswParams};
use vect_or_engine::{dot, VectorMatrix};

const DIM: usize = 384;
const TOP_K: usize = 10;

struct Rng(u64);
impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn unit(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32 + 0.5) / (1u64 << 24) as f32
    }
    fn gauss(&mut self) -> f32 {
        let (u1, u2) = (self.unit(), self.unit());
        (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
    }
}

fn normalize(v: &mut [f32]) {
    let n = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    v.iter_mut().for_each(|x| *x /= n);
}

fn random_unit(rng: &mut Rng) -> Vec<f32> {
    let mut v: Vec<f32> = (0..DIM).map(|_| rng.gauss()).collect();
    normalize(&mut v);
    v
}

fn generate(rng: &mut Rng, clustered: bool, centres: &[Vec<f32>], n: usize) -> Vec<Vec<f32>> {
    (0..n)
        .map(|_| {
            if !clustered {
                return random_unit(rng);
            }
            let c = &centres[(rng.next_u64() % centres.len() as u64) as usize];
            let noise = random_unit(rng);
            let mut v: Vec<f32> = c.iter().zip(&noise).map(|(a, b)| a + 0.7 * b).collect();
            normalize(&mut v);
            v
        })
        .collect()
}

fn arg_list(name: &str, default: &[usize]) -> Vec<usize> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(|v| v.split(',').filter_map(|s| s.parse().ok()).collect())
        .unwrap_or_else(|| default.to_vec())
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

fn percentile(v: &[f64], p: f64) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    s[((s.len() as f64 * p) as usize).min(s.len() - 1)]
}

struct Shard {
    offset: usize,
    index: HnswIndex,
}

struct ShardedHnsw {
    shards: Vec<Shard>,
}

impl ShardedHnsw {
    /// Split `matrix` into `s` contiguous parts and build each with the sequential code.
    /// Returns the index, the wall-clock build s and the sum of per-shard build s.
    fn build(params: HnswParams, matrix: &VectorMatrix, s: usize, pool: &rayon::ThreadPool) -> (Self, f64, f64) {
        let n = matrix.len();
        let bounds: Vec<(usize, usize)> = (0..s).map(|k| (k * n / s, (k + 1) * n / s)).collect();
        let t = Instant::now();
        let built: Vec<(Shard, f64)> = pool.install(|| {
            bounds
                .par_iter()
                .map(|&(lo, hi)| {
                    let mut m = VectorMatrix::with_capacity(matrix.dim(), hi - lo);
                    for i in lo..hi {
                        m.push_row(matrix.row(i)).unwrap();
                    }
                    let t = Instant::now();
                    let index = HnswIndex::build_from_matrix(params, m.into_shared());
                    (Shard { offset: lo, index }, t.elapsed().as_secs_f64())
                })
                .collect()
        });
        let wall = t.elapsed().as_secs_f64();
        let sum = built.iter().map(|(_, s)| s).sum();
        (ShardedHnsw { shards: built.into_iter().map(|(sh, _)| sh).collect() }, wall, sum)
    }

    fn merge(parts: Vec<Vec<(f32, usize)>>) -> Vec<(f32, usize)> {
        let mut all: Vec<(f32, usize)> = parts.into_iter().flatten().collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        all.truncate(TOP_K);
        all
    }

    fn one(sh: &Shard, q: &[f32], ef: usize) -> Vec<(f32, usize)> {
        sh.index.search_with(q, TOP_K, ef).into_iter().map(|(sc, i)| (sc, i + sh.offset)).collect()
    }

    fn search_seq(&self, q: &[f32], ef: usize) -> Vec<(f32, usize)> {
        Self::merge(self.shards.iter().map(|sh| Self::one(sh, q, ef)).collect())
    }

    fn search_pool(&self, q: &[f32], ef: usize, pool: &rayon::ThreadPool) -> Vec<(f32, usize)> {
        Self::merge(pool.install(|| self.shards.par_iter().map(|sh| Self::one(sh, q, ef)).collect()))
    }
}

fn exact_top(matrix: &VectorMatrix, q: &[f32]) -> Vec<usize> {
    let mut sc: Vec<(f32, usize)> = (0..matrix.len()).map(|i| (dot(matrix.row(i), q), i)).collect();
    sc.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    sc.truncate(TOP_K);
    sc.into_iter().map(|(_, i)| i).collect()
}

fn main() {
    let sizes = arg_list("--sizes", &[10_000, 20_000]);
    let shard_counts = arg_list("--shards", &[1, 2, 4, 8]);
    let queries = arg_list("--queries", &[200])[0];
    let runs = arg_list("--runs", &[3])[0];
    let cpus = std::thread::available_parallelism().map_or(2, |n| n.get());
    let build_pool = rayon::ThreadPoolBuilder::new().num_threads((cpus - 1).max(1)).build().unwrap();
    let search_pool = rayon::ThreadPoolBuilder::new().num_threads((cpus - 1).max(1)).build().unwrap();
    println!("logical CPUs: {cpus}, build/search pool threads: {}, runs: {runs}", (cpus - 1).max(1));
    println!("| shape | N | S | build wall s | build sum s | recall@10 | seq p50 us | seq p99 us | pool p50 us | pool p99 us |");
    println!("| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");

    for clustered in [false, true] {
        for &n in &sizes {
            let mut rng = Rng(0x5EED_2026_1106 ^ clustered as u64);
            let centres: Vec<Vec<f32>> = (0..50).map(|_| random_unit(&mut rng)).collect();
            let data = generate(&mut rng, clustered, &centres, n);
            let mut qs = generate(&mut rng, clustered, &centres, queries);
            qs.iter_mut().for_each(|q| normalize(q));
            let matrix = Arc::new(VectorMatrix::from_rows(&data).unwrap());
            drop(data);
            let truth: Vec<Vec<usize>> = qs.iter().map(|q| exact_top(&matrix, q)).collect();
            let ef = default_ef(TOP_K);

            for &s in &shard_counts {
                let (mut wall, mut sum, mut rec) = (vec![], vec![], vec![]);
                let (mut sp50, mut sp99, mut pp50, mut pp99) = (vec![], vec![], vec![], vec![]);
                for _ in 0..runs {
                    let (idx, w, su) = ShardedHnsw::build(HnswParams::default(), &matrix, s, &build_pool);
                    wall.push(w);
                    sum.push(su);
                    let mut hits = 0usize;
                    let (mut st, mut pt) = (vec![], vec![]);
                    for (q, tr) in qs.iter().zip(&truth) {
                        let t = Instant::now();
                        let found = idx.search_seq(q, ef);
                        st.push(t.elapsed().as_secs_f64() * 1e6);
                        let t = Instant::now();
                        std::hint::black_box(idx.search_pool(q, ef, &search_pool));
                        pt.push(t.elapsed().as_secs_f64() * 1e6);
                        hits += found.iter().filter(|(_, i)| tr.contains(i)).count();
                    }
                    rec.push(hits as f64 / (queries * TOP_K) as f64);
                    sp50.push(percentile(&st, 0.5));
                    sp99.push(percentile(&st, 0.99));
                    pp50.push(percentile(&pt, 0.5));
                    pp99.push(percentile(&pt, 0.99));
                }
                println!(
                    "| {} | {} | {} | {:.1} | {:.1} | {:.4} | {:.0} | {:.0} | {:.0} | {:.0} |",
                    if clustered { "clustered" } else { "uniform" },
                    n,
                    s,
                    median(wall),
                    median(sum),
                    median(rec),
                    median(sp50),
                    median(sp99),
                    median(pp50),
                    median(pp99)
                );
            }
        }
    }
}
