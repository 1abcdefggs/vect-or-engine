// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! spaces / load_vectors / add_space / search_space. All values are invented.
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use vect_engine_core::vectors::{
    Fingerprint, Query, SearchOpts, SpaceHits, SpaceInfo, VectorSpace,
};
use vect_engine_core::{Engine, EngineError, Folder};

fn scratch() -> PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("vect-engine-vec-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample-package/manifest.json");
    fs::copy(fixture, dir.join("manifest.json")).unwrap();
    dir
}

fn info(space: &str, dim: usize) -> SpaceInfo {
    serde_json::from_value(serde_json::json!({
        "space": space, "model": {"id": "m", "revision": "r1"}, "dimensions": dim, "runDtype": "fp32",
        "storageDtype": "float32", "pooling": "mean", "normalize": true, "metric": "cosine",
        "roles": {"query": "query: ", "passage": "passage: "}
    })).unwrap()
}

fn fp(dim: usize) -> Fingerprint {
    Fingerprint {
        revision: "r1".into(),
        pooling: "mean".into(),
        normalize: true,
        metric: "cosine".into(),
        prefix: "query: ".into(),
        dim,
        dtype: "fp32".into(),
    }
}

fn names(n: usize) -> Vec<String> {
    (0..n).map(|i| format!("s{i}")).collect()
}

/// The json and tensor of one space, open to edits before they are written.
struct Files {
    json: serde_json::Value,
    meta: serde_json::Value,
    dtype: &'static str,
    shape: Vec<usize>,
    bytes: Vec<u8>,
}

fn files(space: &str, refs: &[&str], rows: &[[f32; 3]]) -> Files {
    let sha: String = Sha256::digest(refs.join("\n").as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let mut json = serde_json::to_value(info(space, 3)).unwrap();
    // every index is 0, as the writer does today: the row order is the array order
    json["rows"] = refs
        .iter()
        .map(|r| serde_json::json!({"ref": r, "field": "combined", "index": 0, "textSha256": "0"}))
        .collect();
    json["modality"] = "text".into();
    Files {
        json,
        meta: serde_json::json!({"space": space, "modelId": "m", "revision": "r1", "rowsSha256": sha}),
        dtype: "F32",
        shape: vec![refs.len(), 3],
        bytes: rows
            .iter()
            .flatten()
            .flat_map(|x| x.to_le_bytes())
            .collect(),
    }
}

impl Files {
    fn write(&self, dir: &Path, stem: &str) {
        fs::write(
            dir.join(format!("{stem}.vec.json")),
            serde_json::to_vec(&self.json).unwrap(),
        )
        .unwrap();
        let header = serde_json::json!({"__metadata__": self.meta,
            "vectors": {"dtype": self.dtype, "shape": self.shape, "data_offsets": [0, self.bytes.len()]}});
        let header = serde_json::to_vec(&header).unwrap();
        let mut out = (header.len() as u64).to_le_bytes().to_vec();
        out.extend(header);
        out.extend(&self.bytes);
        fs::write(dir.join(format!("{stem}.vec.safetensors")), out).unwrap();
    }
}

const ROWS: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.6, 0.8, 0.0]];

fn opened(dir: &Path) -> Engine {
    let mut e = Engine::new();
    e.open_package(dir).unwrap();
    e
}

fn search(
    e: &Engine,
    space: &str,
    f: &Fingerprint,
    vectors: &[Vec<f32>],
    top_k: usize,
    refs: &[&str],
) -> Result<Vec<SpaceHits>, EngineError> {
    let refs: Vec<String> = refs.iter().map(|r| r.to_string()).collect();
    e.search_space(
        space,
        &Query {
            fingerprint: f,
            vectors,
        },
        &SearchOpts { top_k, refs: &refs },
    )
}

fn found(h: &SpaceHits) -> Vec<&str> {
    h.hits.iter().map(|c| c.reference.as_str()).collect()
}

#[test]
fn several_spaces_are_listed_in_file_name_order_and_load_by_id() {
    let dir = scratch();
    files("zeta", &["a", "b", "c"], &ROWS).write(&dir, "ex.zeta");
    files("alpha", &["x"], &ROWS[..1]).write(&dir, "ex.alpha");
    let mut e = opened(&dir);
    let spaces = e.spaces(&dir).unwrap();
    assert_eq!(
        spaces
            .iter()
            .map(|s| (s.space.as_str(), s.count))
            .collect::<Vec<_>>(),
        [("alpha", 1), ("zeta", 3)]
    );
    assert_eq!(e.load_vectors(&dir, "zeta").unwrap(), 3);
    assert_eq!(e.load_vectors(&dir, "alpha").unwrap(), 1);
    assert_eq!(
        e.load_vectors(&dir, "nope").unwrap_err(),
        EngineError::SpaceNotFound("nope".into())
    );
    assert_eq!(
        search(&e, "nope", &fp(3), &[vec![1.0, 0.0, 0.0]], 1, &[]).unwrap_err(),
        EngineError::SpaceNotFound("nope".into())
    );
}

#[test]
fn row_order_is_the_array_order_and_loading_again_replaces() {
    let dir = scratch();
    files("s", &["c", "a", "b"], &ROWS).write(&dir, "ex.s");
    let mut e = opened(&dir);
    e.load_vectors(&dir, "s").unwrap();
    let hit = &search(&e, "s", &fp(3), &[vec![0.0, 1.0, 0.0]], 3, &[]).unwrap()[0];
    assert_eq!(found(hit), ["a", "b", "c"]);
    files("s", &["only"], &ROWS[..1]).write(&dir, "ex.s");
    assert_eq!(e.load_vectors(&dir, "s").unwrap(), 1);
    assert_eq!(
        search(&e, "s", &fp(3), &[vec![0.0, 1.0, 0.0]], 3, &[]).unwrap()[0].count,
        1
    );
}

#[test]
fn a_space_id_need_not_match_the_file_name() {
    let dir = scratch();
    files("org/model", &["a"], &ROWS[..1]).write(&dir, "ex.org-model");
    let mut e = opened(&dir);
    assert_eq!(e.load_vectors(&dir, "org/model").unwrap(), 1);
    assert_eq!(
        e.load_vectors(&dir, "org-model").unwrap_err(),
        EngineError::SpaceNotFound("org-model".into())
    );
}

#[test]
fn files_of_one_space_follow_each_other() {
    let dir = scratch();
    files("s", &["a", "b"], &ROWS[..2]).write(&dir, "one.s");
    // the repeated "a" has another vector here, and "c" ties with the first "a"
    files("s", &["a", "c"], &[ROWS[1], ROWS[0]]).write(&dir, "two.s");
    let mut e = opened(&dir);
    assert_eq!(e.load_vectors(&dir, "s").unwrap(), 3); // "a" of the second file is a duplicate
    let hit = &search(&e, "s", &fp(3), &[vec![1.0, 0.0, 0.0]], 3, &["a"]).unwrap()[0];
    assert_eq!(hit.refs, [Some(1.0)]); // the vector of the first file
    assert_eq!(found(hit), ["a", "c", "b"]); // equal hits in file order
    let mut other = files("s", &["d"], &ROWS[..1]);
    other.json["roles"]["query"] = "q: ".into();
    other.write(&dir, "zzz.s");
    assert!(
        matches!(e.load_vectors(&dir, "s"), Err(EngineError::InvalidFile { file, .. }) if file == "zzz.s.vec.json")
    );
}

#[test]
fn a_duplicate_ref_keeps_its_first_row() {
    let dir = scratch();
    files("s", &["a", "a", "b"], &ROWS).write(&dir, "ex.s");
    let mut e = opened(&dir);
    assert_eq!(e.load_vectors(&dir, "s").unwrap(), 2);
    let hit = &search(&e, "s", &fp(3), &[vec![1.0, 0.0, 0.0]], 2, &["a", "b"]).unwrap()[0];
    assert_eq!(found(hit), ["a", "b"]);
    assert_eq!(hit.refs, [Some(1.0), Some(0.6)]);
}

#[test]
fn every_refused_file_is_named_with_a_reason() {
    type Edit = Box<dyn Fn(&mut Files)>;
    let cases: Vec<(&str, &str, Edit)> = vec![
        (
            "storageDtype",
            "json",
            Box::new(|f| f.json["storageDtype"] = "float16".into()),
        ),
        (
            "metric",
            "json",
            Box::new(|f| f.json["metric"] = "dot".into()),
        ),
        (
            "normalize",
            "json",
            Box::new(|f| f.json["normalize"] = false.into()),
        ),
        (
            "normalize",
            "json",
            Box::new(|f| {
                f.json.as_object_mut().unwrap().remove("normalize");
            }),
        ),
        (
            "metadata space",
            "safetensors",
            Box::new(|f| f.meta["space"] = "t".into()),
        ),
        (
            "metadata modelId",
            "safetensors",
            Box::new(|f| f.meta["modelId"] = "n".into()),
        ),
        (
            "metadata revision",
            "safetensors",
            Box::new(|f| f.meta["revision"] = "r2".into()),
        ),
        (
            "metadata rowsSha256",
            "safetensors",
            Box::new(|f| f.json["rows"].as_array_mut().unwrap().swap(0, 1)),
        ),
        ("not F32", "safetensors", Box::new(|f| f.dtype = "I32")),
        ("shape", "safetensors", Box::new(|f| f.shape = vec![1, 9])),
        (
            "",
            "safetensors",
            Box::new(|f| {
                f.bytes.truncate(32);
            }),
        ),
        (
            "not finite",
            "safetensors",
            Box::new(|f| f.bytes[..4].copy_from_slice(&f32::NAN.to_le_bytes())),
        ),
        (
            "length",
            "safetensors",
            Box::new(|f| f.bytes[..4].copy_from_slice(&1.02f32.to_le_bytes())),
        ),
        (
            "rows",
            "json",
            Box::new(|f| {
                f.json.as_object_mut().unwrap().remove("rows");
            }),
        ),
    ];
    for (reason, kind, edit) in cases {
        let dir = scratch();
        let mut f = files("s", &["a", "b", "c"], &ROWS);
        edit(&mut f);
        f.write(&dir, "ex.s");
        match opened(&dir).load_vectors(&dir, "s") {
            Err(EngineError::InvalidFile { file, reason: why }) => {
                assert_eq!(file, format!("ex.s.vec.{kind}"), "{reason}: {why}");
                assert!(why.contains(reason), "{reason}: {why}");
            }
            other => panic!("{reason}: {other:?}"),
        }
    }
}

#[test]
fn a_missing_tensor_or_tensor_file_and_an_unreadable_json_are_refused() {
    let dir = scratch();
    files("s", &["a"], &ROWS[..1]).write(&dir, "ex.s");
    let mut e = opened(&dir);
    let tensor = dir.join("ex.s.vec.safetensors");
    let bytes = fs::read(&tensor).unwrap();
    let at = bytes.windows(9).position(|w| w == b"\"vectors\"").unwrap();
    let mut renamed = bytes.clone();
    renamed[at + 1] = b'w';
    fs::write(&tensor, renamed).unwrap();
    assert!(
        matches!(e.load_vectors(&dir, "s"), Err(EngineError::InvalidFile { file, .. }) if file == "ex.s.vec.safetensors")
    );
    fs::remove_file(&tensor).unwrap();
    assert!(
        matches!(e.load_vectors(&dir, "s"), Err(EngineError::InvalidFile { file, .. }) if file == "ex.s.vec.safetensors")
    );
    fs::write(dir.join("ex.s.vec.json"), "{").unwrap();
    assert!(
        matches!(e.spaces(&dir), Err(EngineError::InvalidFile { file, .. }) if file == "ex.s.vec.json")
    );
}

#[test]
fn a_length_within_tolerance_and_unknown_json_keys_are_accepted() {
    let dir = scratch();
    let mut f = files("s", &["a"], &[[1.005, 0.0, 0.0]]);
    f.json["later"] = serde_json::json!({"x": 1});
    f.json["model"]["extra"] = true.into();
    f.write(&dir, "ex.s");
    assert_eq!(opened(&dir).load_vectors(&dir, "s").unwrap(), 1);
}

#[test]
fn vector_loaders_need_an_opened_package() {
    let dir = scratch();
    let mut e = Engine::new();
    assert_eq!(e.spaces(&dir).unwrap_err(), EngineError::PackageNotOpened);
    assert_eq!(
        e.load_vectors(&dir, "s").unwrap_err(),
        EngineError::PackageNotOpened
    );
}

#[test]
fn add_space_has_the_same_checks_and_needs_no_package() {
    let mut e = Engine::new();
    let flat: Vec<f32> = ROWS.concat();
    assert_eq!(
        e.add_space(info("m", 3), names(3), flat.clone()).unwrap(),
        3
    );
    assert_eq!(
        found(&search(&e, "m", &fp(3), &[vec![0.0, 1.0, 0.0]], 1, &[]).unwrap()[0]),
        ["s1"]
    );
    let mut wrong = info("m", 3);
    wrong.metric = "l2".into();
    for bad in [
        e.add_space(wrong, names(3), flat.clone()),
        e.add_space(info("m", 3), names(2), flat.clone()),
        e.add_space(info("m", 0), vec![], vec![]),
        e.add_space(info("m", 3), names(1), vec![2.0, 0.0, 0.0]),
    ] {
        assert!(matches!(bad, Err(EngineError::InvalidFile { file, .. }) if file == "m"));
    }
    // a refused replacement keeps the loaded space
    assert_eq!(
        search(&e, "m", &fp(3), &[vec![1.0, 0.0, 0.0]], 0, &[]).unwrap()[0].count,
        3
    );
}

#[test]
fn refs_keep_the_asked_order_with_unknown_and_repeated_ones() {
    let mut e = Engine::new();
    e.add_space(info("m", 3), names(3), ROWS.concat()).unwrap();
    let hit = &search(
        &e,
        "m",
        &fp(3),
        &[vec![1.0, 0.0, 0.0]],
        0,
        &["s2", "zz", "s0", "s2"],
    )
    .unwrap()[0];
    assert!(hit.hits.is_empty());
    assert_eq!(hit.refs, [Some(0.6), None, Some(1.0), Some(0.6)]);
}

/// Deterministic unit vectors, enough rows for several parallel tasks.
fn random(rows: usize, dim: usize, seed: u64) -> Vec<f32> {
    let mut s = seed;
    let mut data: Vec<f32> = (0..rows * dim)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 40) as f32 / 16_777_216.0 - 0.5
        })
        .collect();
    for row in data.chunks_exact_mut(dim) {
        let len = row
            .iter()
            .map(|x| f64::from(*x).powi(2))
            .sum::<f64>()
            .sqrt() as f32;
        row.iter_mut().for_each(|x| *x /= len);
    }
    data
}

#[test]
fn hits_and_statistics_match_a_direct_calculation_for_any_thread_count() {
    let (rows, dim) = (5000, 19);
    let data = random(rows, dim, 7);
    let mut e = Engine::new();
    e.add_space(info("m", dim), names(rows), data.clone())
        .unwrap();
    let queries = [random(1, dim, 11), random(1, dim, 13)];
    let both = search(&e, "m", &fp(dim), &queries, 100, &["s4999"]).unwrap();
    for (query, hit) in queries.iter().zip(&both) {
        let sims: Vec<f64> = data
            .chunks_exact(dim)
            .map(|row| row.iter().zip(query).map(|(a, b)| f64::from(a * b)).sum())
            .collect();
        let mean = sims.iter().sum::<f64>() / rows as f64;
        let sd = (sims.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / rows as f64).sqrt();
        assert!((f64::from(hit.mean) - mean).abs() < 1e-6 && (f64::from(hit.sd) - sd).abs() < 1e-6);
        let mut order: Vec<usize> = (0..rows).collect();
        order.sort_by(|&a, &b| sims[b].total_cmp(&sims[a]));
        assert_eq!(
            found(hit),
            order[..100]
                .iter()
                .map(|i| format!("s{i}"))
                .collect::<Vec<_>>()
        );
        assert!((f64::from(hit.refs[0].unwrap()) - sims[4999]).abs() < 1e-6);
        // two vectors give the same as two single calls
        assert_eq!(
            &search(
                &e,
                "m",
                &fp(dim),
                std::slice::from_ref(query),
                100,
                &["s4999"]
            )
            .unwrap()[0],
            hit
        );
    }
    for threads in [1, 3] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        assert_eq!(
            pool.install(|| search(&e, "m", &fp(dim), &queries, 100, &["s4999"]))
                .unwrap(),
            both,
            "{threads} threads"
        );
    }
}

#[test]
fn ties_follow_row_order_and_top_k_may_exceed_the_space() {
    let rows = 3000;
    let mut e = Engine::new();
    e.add_space(info("m", 3), names(rows), [1.0, 0.0, 0.0].repeat(rows))
        .unwrap();
    let q = [vec![1.0, 0.0, 0.0]];
    let top = &search(&e, "m", &fp(3), &q, 5, &[]).unwrap()[0];
    assert_eq!(found(top), ["s0", "s1", "s2", "s3", "s4"]);
    assert_eq!((top.mean, top.sd), (1.0, 0.0));
    assert_eq!(
        search(&e, "m", &fp(3), &q, usize::MAX, &[]).unwrap()[0]
            .hits
            .len(),
        rows
    );
}

#[test]
fn an_empty_space_gives_no_hits() {
    let mut e = Engine::new();
    assert_eq!(e.add_space(info("m", 3), vec![], vec![]).unwrap(), 0);
    let hit = &search(&e, "m", &fp(3), &[vec![1.0, 0.0, 0.0]], 5, &["a"]).unwrap()[0];
    assert_eq!(
        (hit.hits.len(), hit.mean, hit.sd, hit.count, hit.refs[0]),
        (0, 0.0, 0.0, 0, None)
    );
}

#[test]
fn query_rules_dtype_does_not_refuse_the_rest_does() {
    let mut e = Engine::new();
    e.add_space(info("m", 3), names(3), ROWS.concat()).unwrap();
    let good = vec![vec![3.0, 0.0, 0.0]];
    let mut q8 = fp(3);
    q8.dtype = "q8".into();
    assert_eq!(
        search(&e, "m", &q8, &good, 1, &[]).unwrap()[0].hits[0].sim,
        1.0
    ); // normalised before the scan
    let mut other = fp(3);
    other.revision = "r2".into();
    other.prefix = String::new();
    assert_eq!(
        search(&e, "m", &other, &good, 1, &[]).unwrap_err(),
        EngineError::FingerprintMismatch(vec!["revision", "prefix"])
    );
    let short = [vec![1.0, 0.0]];
    assert_eq!(
        search(&e, "m", &fp(3), &short, 1, &[]).unwrap_err(),
        EngineError::DimensionMismatch { want: 3, got: 2 }
    );
    assert_eq!(
        search(&e, "m", &fp(4), &good, 1, &[]).unwrap_err(),
        EngineError::DimensionMismatch { want: 3, got: 4 }
    );
    for bad in [
        vec![],
        vec![vec![0.0; 3]],
        vec![vec![f32::NAN, 0.0, 0.0]],
        vec![vec![f32::INFINITY, 0.0, 0.0]],
        vec![good[0].clone(); 5],
    ] {
        assert!(
            matches!(
                search(&e, "m", &fp(3), &bad, 1, &[]),
                Err(EngineError::InvalidQuery(_))
            ),
            "{bad:?}"
        );
    }
}

#[test]
fn a_load_that_began_before_open_package_is_refused() {
    let dir = scratch();
    files("s", &["a"], &ROWS[..1]).write(&dir, "ex.s");
    let mut e = opened(&dir);
    let from_files = e.vector_ticket(&Folder::new(&dir)).unwrap();
    let from_memory = e.load_ticket();
    let space = VectorSpace::from_dir(&dir, "s").unwrap();
    e.open_package(&dir).unwrap();
    assert_eq!(
        e.insert_space(from_files, space).unwrap_err(),
        EngineError::PackageChanged
    );
    let space = VectorSpace::new(info("s", 3), names(1), ROWS[0].to_vec()).unwrap();
    assert_eq!(
        e.insert_space(from_memory, space).unwrap_err(),
        EngineError::PackageChanged
    );
    assert_eq!(
        search(&e, "s", &fp(3), &[vec![1.0, 0.0, 0.0]], 1, &[]).unwrap_err(),
        EngineError::SpaceNotFound("s".into())
    );
    assert_eq!(e.load_vectors(&dir, "s").unwrap(), 1);
}

#[test]
fn many_equal_similarities_rank_like_a_full_sort() {
    let (rows, dim) = (5000, 7);
    // WHY 40 distinct rows repeated: most ranks are ties, inside a block and across parallel tasks.
    let distinct = random(40, dim, 3);
    let data: Vec<f32> = (0..rows)
        .flat_map(|i| distinct[(i * 17 % 40) * dim..][..dim].to_vec())
        .collect();
    let mut e = Engine::new();
    e.add_space(info("m", dim), names(rows), data.clone())
        .unwrap();
    let query = vec![random(1, dim, 5)];
    // one hit per row: top_k = rows never drops anything, so it is the reference order
    let all = search(&e, "m", &fp(dim), &query, rows, &[])
        .unwrap()
        .remove(0)
        .hits;
    let mut sorted = all.clone();
    sorted.sort_by(|a, b| {
        let row =
            |c: &vect_engine_core::vectors::Candidate| c.reference[1..].parse::<usize>().unwrap();
        b.sim.total_cmp(&a.sim).then(row(a).cmp(&row(b)))
    });
    assert_eq!(all, sorted);
    for top_k in [1, 2, 63, 64, 100, 125, 126, 1000, 4999] {
        let hits = search(&e, "m", &fp(dim), &query, top_k, &[])
            .unwrap()
            .remove(0)
            .hits;
        assert_eq!(hits, sorted[..top_k], "top_k {top_k}");
    }
}

#[test]
fn files_of_one_space_must_use_the_same_text_template() {
    // the last case: absent in the first file, present in the second
    for (key, other) in [
        ("id", "nameOnly"),
        ("version", "2"),
        ("cleaningRuleVersion", "1"),
    ] {
        let dir = scratch();
        let mut first = files("s", &["a"], &ROWS[..1]);
        first.json["textTemplate"] = serde_json::json!({"id": "name", "version": "1"});
        first.write(&dir, "one.s");
        let mut second = files("s", &["b"], &ROWS[..1]);
        second.json["textTemplate"] = first.json["textTemplate"].clone();
        second.json["textTemplate"][key] = other.into();
        second.write(&dir, "two.s");
        match opened(&dir).load_vectors(&dir, "s") {
            Err(EngineError::InvalidFile { file, reason }) => {
                assert_eq!(file, "two.s.vec.json");
                assert!(reason.contains("text template"), "{reason}");
            }
            other => panic!("expected InvalidFile, got {other:?}"),
        }
    }
}

#[test]
fn a_damaged_file_of_another_space_does_not_stop_a_load() {
    let dir = scratch();
    files("s", &["a"], &ROWS[..1]).write(&dir, "ex.s");
    fs::write(
        dir.join("ex.other.vec.json"),
        r#"{"space":"other","rows":[{"ref""#,
    )
    .unwrap();
    let mut e = opened(&dir);
    assert_eq!(e.load_vectors(&dir, "s"), Ok(1));
    // the damaged file is still an error for its own space and for the list
    for got in [e.load_vectors(&dir, "other").err(), e.spaces(&dir).err()] {
        assert!(
            matches!(got, Some(EngineError::InvalidFile { ref file, .. }) if file == "ex.other.vec.json"),
            "{got:?}"
        );
    }
}

#[test]
fn a_file_whose_space_cannot_be_read_stops_every_load() {
    let dir = scratch();
    files("s", &["a"], &ROWS[..1]).write(&dir, "ex.s");
    fs::write(dir.join("ex.x.vec.json"), r#"{"model":{"id""#).unwrap();
    match opened(&dir).load_vectors(&dir, "s") {
        Err(EngineError::InvalidFile { file, .. }) => assert_eq!(file, "ex.x.vec.json"),
        other => panic!("expected InvalidFile, got {other:?}"),
    }
}
