//! Unknown fields of the package files are accepted and named. The package here is invented and uses every field
//! the format defines, so it also fails when a table in src/unknown.rs misses one.
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use vect_engine_core::{Engine, EngineError};

const HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const VEC_FILE: &str = "ex.s.vec.json";

fn manifest() -> Value {
    json!({
        "format": "vect-dictionary", "formatVersion": "4.0",
        "package": {"@id": "ex", "label": "Ex", "version": "1", "license": "CC0", "email": "a@example.org",
            "subject": "s", "requires": [{"ref": "base", "version": "1", "url": "u"}]},
        "lexicons": [{"lexicon": {"ref": "ex", "version": "1"}, "file": "ex.wn.json"}],
        "sources": [{"id": "s1",
            "meta": {"label": "l", "url": "u", "license": "l", "citation": "c", "publisher": "p", "creator": "c",
                "version": "1", "date": "d"},
            "role": "r", "createdBy": "c", "posTagset": "p",
            "original": {"fileName": "f", "encoding": "utf-8", "sha256": HASH, "importSettings": {"any": {"deep": 1}}},
            "fetched": {"from": "a", "to": "b"}}],
        "distribution": "personal",
        "build": {"mode": "normal", "profile": {"id": "p", "version": "1", "hash": "h"}, "layerMapVersion": "1",
            "inflectionRule": {"id": "r", "version": "1"},
            "thresholdConfirmations": [{"threshold": 0.8, "model": "m", "space": "s"}]}
    })
}

fn graph() -> Value {
    let row = json!({"from": "a", "to": {"value": {"any": 1}, "unit": "m", "datatype": "int"}, "relType": "r",
        "ctx": ["edo"], "period": {"from": "1", "to": "2"}, "attestation": "unknown",
        "sources": [{"sourceId": "s1", "agrees": true}], "status": "proposed", "statusDate": "d",
        "method": "LexicalMatching", "source": "s", "confidenceScore": 0.5, "similarityScore": 0.5,
        "similarityMeasure": "m", "reviewer": "r", "curationRule": "c", "date": "d", "note": "n"});
    json!({"edges": [row.clone(), row]})
}

fn ground() -> Value {
    json!({"sourceId": "s1", "location": {"kind": "row", "value": "1"}, "text": "t", "sha256": HASH,
        "targets": [{"id": "a", "path": "p"}], "retrievedAt": "d", "revision": "r"})
}

fn vec_json() -> Value {
    let row = json!({"ref": "a", "field": "f", "index": 0, "textSha256": HASH, "truncated": false});
    json!({"space": "s", "model": {"id": "m", "hfId": "h", "revision": "r"}, "dimensions": 2, "runDtype": "q8",
        "storageDtype": "float32", "pooling": "mean", "normalize": true, "metric": "cosine",
        "roles": {"query": "q", "passage": "p"}, "modality": "text",
        "textTemplate": {"id": "t", "version": "1", "cleaningRuleVersion": "1"}, "rows": [row.clone(), row]})
}

/// A package folder; `ground` holds one value per line.
struct Files {
    manifest: Value,
    graph: Value,
    ground: Vec<Value>,
    vec: Value,
}

impl Files {
    fn full() -> Self {
        Files {
            manifest: manifest(),
            graph: graph(),
            ground: vec![ground(), ground()],
            vec: vec_json(),
        }
    }

    fn write(&self) -> PathBuf {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("vect-unknown-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let lines: Vec<String> = self.ground.iter().map(Value::to_string).collect();
        fs::write(dir.join("manifest.json"), self.manifest.to_string()).unwrap();
        fs::write(dir.join("graph.json"), self.graph.to_string()).unwrap();
        fs::write(dir.join("ground.jsonl"), lines.join("\n")).unwrap();
        fs::write(dir.join(VEC_FILE), self.vec.to_string()).unwrap();
        dir
    }

    /// The unknown fields of manifest, graph, ground and vector file.
    fn report(&self) -> Result<[Vec<String>; 4], EngineError> {
        let dir = self.write();
        let mut e = Engine::new();
        let manifest = e.open_package(&dir)?.unknown_fields;
        let graph = e.load_graph(&dir)?.unknown_fields;
        let ground = e.check_ground(&dir)?.unknown_fields;
        let vec = e.spaces(&dir)?.remove(0).unknown_fields;
        fs::remove_dir_all(&dir).unwrap();
        Ok([manifest, graph, ground, vec])
    }
}

/// Adds `zz` to the object at each pointer and returns the names that must come back.
fn add_zz(doc: &mut Value, file: &str, levels: &[(&str, &str)]) -> Vec<String> {
    let mut want = Vec::new();
    for (pointer, path) in levels {
        let object = doc.pointer_mut(pointer).and_then(Value::as_object_mut);
        object
            .unwrap_or_else(|| panic!("no object at {pointer}"))
            .insert("zz".into(), json!({"inner": 1}));
        want.push(format!("{file}: {path}"));
    }
    want.sort();
    want
}

#[test]
fn a_package_with_only_format_fields_reports_nothing() {
    let none: [Vec<String>; 4] = Default::default();
    assert_eq!(Files::full().report().unwrap(), none);
}

#[test]
fn an_unknown_field_at_every_level_loads_and_is_reported_once() {
    let mut files = Files::full();
    let manifest = add_zz(
        &mut files.manifest,
        "manifest.json",
        &[
            ("", "zz"),
            ("/package", "package.zz"),
            ("/package/requires/0", "package.requires[].zz"),
            ("/lexicons/0", "lexicons[].zz"),
            ("/lexicons/0/lexicon", "lexicons[].lexicon.zz"),
            ("/sources/0", "sources[].zz"),
            ("/sources/0/meta", "sources[].meta.zz"),
            ("/sources/0/original", "sources[].original.zz"),
            ("/sources/0/fetched", "sources[].fetched.zz"),
            ("/build", "build.zz"),
            ("/build/profile", "build.profile.zz"),
            ("/build/inflectionRule", "build.inflectionRule.zz"),
            (
                "/build/thresholdConfirmations/0",
                "build.thresholdConfirmations[].zz",
            ),
        ],
    );
    let levels = [
        ("", "zz"),
        ("/edges/0", "edges[].zz"),
        ("/edges/0/to", "edges[].to.zz"),
        ("/edges/0/period", "edges[].period.zz"),
        ("/edges/0/sources/0", "edges[].sources[].zz"),
    ];
    let graph = add_zz(&mut files.graph, "graph.json", &levels);
    // the same names in the second row must not repeat
    files.graph["edges"][1] = files.graph["edges"][0].clone();
    let levels = [
        ("", "zz"),
        ("/location", "location.zz"),
        ("/targets/0", "targets[].zz"),
    ];
    let ground = add_zz(&mut files.ground[0], "ground.jsonl", &levels);
    files.ground[1] = files.ground[0].clone();
    let levels = [
        ("", "zz"),
        ("/model", "model.zz"),
        ("/roles", "roles.zz"),
        ("/textTemplate", "textTemplate.zz"),
        ("/rows/0", "rows[].zz"),
        ("/rows/1", "rows[].zz"),
    ];
    let mut vec = add_zz(&mut files.vec, VEC_FILE, &levels);
    vec.dedup();
    assert_eq!(files.report().unwrap(), [manifest, graph, ground, vec]);
}

#[test]
fn a_misspelt_name_is_reported() {
    let mut files = Files::full();
    files.ground[0]["sourceID"] = "s1".into();
    assert_eq!(files.report().unwrap()[2], ["ground.jsonl: sourceID"]);
}

#[test]
fn unknown_fields_do_not_excuse_a_wrong_type_or_a_missing_field() {
    let invalid = |edit: fn(&mut Files)| {
        let mut files = Files::full();
        files.manifest["zz"] = 1.into();
        files.graph["zz"] = 1.into();
        files.vec["zz"] = 1.into();
        edit(&mut files);
        match files.report() {
            Err(EngineError::InvalidFile { file, .. }) => file,
            other => panic!("expected InvalidFile, got {other:?}"),
        }
    };
    assert_eq!(
        invalid(|f| f.manifest["package"]["label"] = 1.into()),
        "manifest.json"
    );
    assert_eq!(
        invalid(|f| f.manifest["package"] = json!({"zz": 1})),
        "manifest.json"
    );
    assert_eq!(
        invalid(|f| f.graph["edges"][0]["from"] = 1.into()),
        "graph.json"
    );
    assert_eq!(
        invalid(|f| f.graph["edges"][0]["to"] = json!({"value": 1, "zz": 1})),
        "graph.json"
    );
    assert_eq!(
        invalid(|f| f.graph["edges"][0] = json!({"from": "a", "to": "b", "zz": 1})),
        "graph.json"
    );
    assert_eq!(invalid(|f| f.vec["dimensions"] = "2".into()), VEC_FILE);
    assert_eq!(invalid(|f| f.vec["model"] = json!({"zz": 1})), VEC_FILE);

    // a ground line is checked when it is read
    let mut files = Files::full();
    files.ground = vec![
        json!({"sourceId": 1, "zz": 1}),
        json!({"sourceId": "s", "zz": 1}),
    ];
    let dir = files.write();
    let mut e = Engine::new();
    e.open_package(&dir).unwrap();
    assert!(e.load_ground(&dir).unwrap().available);
    let check = e.check_ground(&dir).unwrap();
    assert_eq!(check.lines, 2);
    assert_eq!(check.unknown_fields, ["ground.jsonl: zz"]);
    assert!(e.ground_line(0).is_err() && e.ground_line(1).is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_ground_counts_lines_and_merges_the_names_of_all_of_them() {
    let mut files = Files::full();
    files.ground = (0..5000)
        .map(|i| {
            let mut line = ground();
            line[format!("zz{}", i % 3)] = i.into();
            line
        })
        .collect();
    let dir = files.write();
    let mut e = Engine::new();
    assert_eq!(e.check_ground(&dir), Err(EngineError::PackageNotOpened));
    e.open_package(&dir).unwrap();
    let check = e.check_ground(&dir).unwrap();
    assert_eq!(check.lines, 5000);
    let want = ["zz0", "zz1", "zz2"].map(|n| format!("ground.jsonl: {n}"));
    assert_eq!(check.unknown_fields, want);
    fs::remove_file(dir.join("ground.jsonl")).unwrap();
    assert_eq!(e.check_ground(&dir).unwrap().lines, 0);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn past_50_names_the_rest_is_counted() {
    let mut files = Files::full();
    for i in 0..60 {
        files.graph[format!("zz{i:02}")] = 1.into();
    }
    let names = &files.report().unwrap()[1];
    assert_eq!(names.len(), 51);
    assert_eq!(names[0], "graph.json: zz00");
    assert_eq!(names[49], "graph.json: zz49");
    assert_eq!(names[50], "and 10 more");
}
