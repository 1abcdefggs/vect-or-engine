// Times search_space on random unit vectors shaped like the full dictionary (107,535 x 384).
// Run: cargo run --release -p vect-engine-core --example scan_bench
// With the argument `load`: times load_vectors on files of that size in a temporary folder (about 165 MB, deleted).
use serde_json::json;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::time::Instant;
use vect_engine_core::mix::Mix;
use vect_engine_core::vectors::{Query, SearchOpts, SpaceInfo};
use vect_engine_core::Engine;

const ROWS: usize = 107_535;
const DIM: usize = 384;
const RUNS: usize = 40;

/// Writes the files as vect-or-generate core/v4/vec does, loads them three times and deletes them.
/// WHY the folder is removed before any result is used: it must not stay behind on a small disk.
fn time_load(data: &[f32]) {
    let dir = std::env::temp_dir().join(format!("vect-engine-loadbench-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let written = write_space(&dir, data);
    let timed = written.map_err(|e| e.to_string()).and_then(|()| {
        std::fs::write(dir.join("manifest.json"), MANIFEST).map_err(|e| e.to_string())?;
        let size = |name: &str| {
            std::fs::metadata(dir.join(name))
                .map(|m| m.len())
                .map_err(|e| e.to_string())
        };
        println!(
            "json {} bytes, safetensors {} bytes",
            size("bench.bench.vec.json")?,
            size("bench.bench.vec.safetensors")?
        );
        let mut engine = Engine::new();
        engine.open_package(&dir).map_err(|e| e.to_string())?;
        for _ in 0..3 {
            let started = Instant::now();
            let rows = engine
                .load_vectors(&dir, "bench")
                .map_err(|e| e.to_string())?;
            println!(
                "load_vectors {rows} rows: {:.0} ms",
                started.elapsed().as_secs_f64() * 1e3
            );
        }
        Ok(())
    });
    std::fs::remove_dir_all(&dir).unwrap();
    timed.unwrap();
}

const MANIFEST: &str = r#"{"format":"vect-dictionary","formatVersion":"4.0","package":{"@id":"bench","label":"b","version":"1","license":"CC0","email":"b@example.com"},"lexicons":[{"lexicon":{"ref":"bench","version":"1"},"file":"bench.wn.json"}],"sources":[],"distribution":"shareable"}"#;

fn write_space(dir: &std::path::Path, data: &[f32]) -> std::io::Result<()> {
    let refs: Vec<String> = (0..ROWS).map(|i| format!("oewn-{i:08}-n")).collect();
    let hex = |text: &str| {
        Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let rows: Vec<_> = refs
        .iter()
        .map(|r| json!({"ref": r, "field": "combined", "index": 0, "textSha256": hex(r)}))
        .collect();
    let head = json!({"space": "bench", "model": {"id": "bench", "revision": "bench"}, "dimensions": DIM, "runDtype": "fp32",
        "storageDtype": "float32", "pooling": "mean", "normalize": true, "metric": "cosine",
        "roles": {"query": "query: ", "passage": "passage: "}, "modality": "text",
        "textTemplate": {"id": "nameLabelDefinition", "version": "1"}, "rows": rows});
    std::fs::write(dir.join("bench.bench.vec.json"), serde_json::to_vec(&head)?)?;
    let header = serde_json::to_vec(&json!({
        "__metadata__": {"space": "bench", "modelId": "bench", "revision": "bench", "rowsSha256": hex(&refs.join("\n"))},
        "vectors": {"dtype": "F32", "shape": [ROWS, DIM], "data_offsets": [0, data.len() * 4]}}))?;
    let mut file = std::io::BufWriter::new(std::fs::File::create(
        dir.join("bench.bench.vec.safetensors"),
    )?);
    file.write_all(&(header.len() as u64).to_le_bytes())?;
    file.write_all(&header)?;
    for x in data {
        file.write_all(&x.to_le_bytes())?;
    }
    file.flush()
}

/// mix_rows over every row with 6 entries each, targets spread over the whole matrix.
fn time_mix(engine: &mut Engine) {
    let refs: Vec<String> = (0..ROWS).map(|i| format!("r{i}")).collect();
    let start: Vec<u32> = (0..=ROWS as u32).map(|i| i * 6).collect();
    let to: Vec<u32> = (0..ROWS * 6)
        .map(|k| (k * 2_654_435 % ROWS) as u32)
        .collect();
    let weight = vec![1.0 / 6.0; ROWS * 6];
    for _ in 0..3 {
        let mix = Mix {
            start: &start,
            to: &to,
            weight: &weight,
        };
        let started = Instant::now();
        let replaced = engine.mix_rows("bench", &refs, mix).unwrap();
        println!(
            "mix_rows {replaced} rows, 6 entries each: {:.0} ms",
            started.elapsed().as_secs_f64() * 1e3
        );
    }
}

fn main() {
    // WHY a fixed xorshift seed: the same data on every run, without another crate.
    let mut s = 1u64;
    let mut random = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        (s >> 40) as f32 / 16_777_216.0 - 0.5
    };
    let mut data: Vec<f32> = (0..ROWS * DIM).map(|_| random()).collect();
    for row in data.as_chunks_mut::<DIM>().0 {
        let len = row
            .iter()
            .map(|x| f64::from(*x).powi(2))
            .sum::<f64>()
            .sqrt() as f32;
        row.iter_mut().for_each(|x| *x /= len);
    }
    if std::env::args().nth(1).as_deref() == Some("load") {
        return time_load(&data);
    }
    let pick = |i: usize| data[(i * 2_654_435 % ROWS) * DIM..][..DIM].to_vec();
    let queries: Vec<Vec<f32>> = (0..RUNS * 2).map(pick).collect();
    let refs: Vec<String> = (0..200).map(|i| format!("r{}", i * 537)).collect();

    let mut info = SpaceInfo {
        space: "bench".into(),
        dimensions: DIM,
        storage_dtype: "float32".into(),
        normalize: true,
        metric: "cosine".into(),
        ..Default::default()
    };
    info.model.revision = "bench".into();
    let mut engine = Engine::new();
    let started = Instant::now();
    engine
        .add_space(info, (0..ROWS).map(|i| format!("r{i}")).collect(), data)
        .unwrap();
    println!(
        "add_space {ROWS} x {DIM}: {:.0} ms",
        started.elapsed().as_secs_f64() * 1e3
    );
    let fingerprint = vect_engine_core::vectors::Fingerprint {
        revision: "bench".into(),
        pooling: String::new(),
        normalize: true,
        metric: "cosine".into(),
        prefix: String::new(),
        dim: DIM,
        dtype: String::new(),
    };

    for n in [1, 2] {
        let mut ms: Vec<f64> = (0..RUNS)
            .map(|run| {
                let query = Query {
                    fingerprint: &fingerprint,
                    vectors: &queries[run * 2..run * 2 + n],
                };
                let started = Instant::now();
                let found = engine
                    .search_space(
                        "bench",
                        &query,
                        &SearchOpts {
                            top_k: 100,
                            refs: &refs,
                        },
                    )
                    .unwrap();
                let elapsed = started.elapsed().as_secs_f64() * 1e3;
                assert_eq!((found.len(), found[0].hits.len()), (n, 100));
                elapsed
            })
            .collect();
        ms.sort_by(f64::total_cmp);
        println!(
            "{n} query vector(s): median {:.2} ms, worst {:.2} ms ({RUNS} runs)",
            (ms[RUNS / 2 - 1] + ms[RUNS / 2]) / 2.0,
            ms[RUNS - 1]
        );
    }
    time_mix(&mut engine);
}
