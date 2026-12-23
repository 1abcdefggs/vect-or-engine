// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! open_package / load_graph / load_ground against a small package shaped like the v4 sample
//! (09-01 section 2, vect-or-generate schemas/v4/). The fixture holds invented values, not a real source.
use std::fs;
use std::path::{Path, PathBuf};
use vect_engine_core::graph::EdgeTarget;
use vect_engine_core::ids::roles;
use vect_engine_core::package::Distribution;
use vect_engine_core::{Engine, EngineError, Opened};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sample-package")
}

/// Copy of the fixture in a fresh temp dir, so a test can break one file.
fn scratch(name: &str) -> PathBuf {
    // tests run in parallel: a counter keeps two calls with the same name apart
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("vect-engine-{name}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for f in ["manifest.json", "ex.wn.json", "graph.json", "ground.jsonl"] {
        fs::copy(fixture().join(f), dir.join(f)).unwrap();
    }
    dir
}
fn invalid(e: EngineError, file: &str) -> String {
    match e {
        EngineError::InvalidFile { file: f, reason } => {
            assert!(f.starts_with(file), "file was {f}");
            reason
        }
        other => panic!("expected InvalidFile, got {other:?}"),
    }
}

#[test]
fn open_package_returns_manifest_lexicons_and_sources() {
    let info = Engine::new().open_package(&fixture()).unwrap();
    let m = &info.manifest;
    assert_eq!(m.package.id, "ex");
    assert_eq!(m.lexicons.len(), 1);
    assert_eq!(m.lexicons[0].file, "ex.wn.json");
    assert_eq!(m.lexicons[0].lexicon.reference, "ex");
    assert_eq!(
        m.sources.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["oewn", "src-sample"]
    );
    assert_eq!(m.distribution, Distribution::Shareable);
    assert!(info.present.contains(&roles::MANIFEST) && info.present.contains(&roles::LEXICON));
    assert!(info.present.contains(&roles::GRAPH) && info.present.contains(&roles::GROUND));
    assert!(!info.present.contains(&roles::MAP));
}

#[test]
fn loaders_are_refused_until_open_package_succeeds() {
    let mut e = Engine::new();
    assert_eq!(
        e.load_graph(&fixture()).unwrap_err(),
        EngineError::PackageNotOpened
    );
    assert_eq!(
        e.load_ground(&fixture()).unwrap_err(),
        EngineError::PackageNotOpened
    );
    // a failed open does not open the gate
    let dir = scratch("gate");
    fs::write(dir.join("manifest.json"), "{}").unwrap();
    assert!(e.open_package(&dir).is_err());
    assert_eq!(
        e.load_graph(&dir).unwrap_err(),
        EngineError::PackageNotOpened
    );
}

#[test]
fn missing_manifest_is_an_io_error() {
    let dir = scratch("nomanifest");
    fs::remove_file(dir.join("manifest.json")).unwrap();
    assert!(matches!(
        Engine::new().open_package(&dir),
        Err(EngineError::Io(_))
    ));
}

fn manifest_with(edit: impl Fn(&mut serde_json::Value)) -> Result<(), EngineError> {
    let dir = scratch("manifest-edit");
    let mut v: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("manifest.json")).unwrap()).unwrap();
    edit(&mut v);
    fs::write(dir.join("manifest.json"), serde_json::to_vec(&v).unwrap()).unwrap();
    Engine::new().open_package(&dir).map(|_| ())
}

type Edit = Box<dyn Fn(&mut serde_json::Value)>;

#[test]
fn manifest_schema_violations_are_rejected() {
    let cases: Vec<(&str, Edit)> = vec![
        (
            "missing license",
            Box::new(|v| {
                v["package"].as_object_mut().unwrap().remove("license");
            }),
        ),
        (
            "missing distribution",
            Box::new(|v| {
                v.as_object_mut().unwrap().remove("distribution");
            }),
        ),
        (
            "empty lexicons",
            Box::new(|v| {
                v["lexicons"] = serde_json::json!([]);
            }),
        ),
        (
            "empty requires",
            Box::new(|v| {
                v["package"]["requires"] = serde_json::json!([]);
            }),
        ),
        (
            "bad distribution",
            Box::new(|v| {
                v["distribution"] = "public".into();
            }),
        ),
        (
            "bad build mode",
            Box::new(|v| {
                v["build"]["mode"] = "fast".into();
            }),
        ),
        (
            "bad sha256",
            Box::new(|v| {
                v["sources"][0]["original"]["sha256"] = "ABC".into();
            }),
        ),
        (
            "importSettings not an object",
            Box::new(|v| {
                v["sources"][0]["original"]["importSettings"] = "x".into();
            }),
        ),
        (
            "source without meta",
            Box::new(|v| {
                v["sources"][1].as_object_mut().unwrap().remove("meta");
            }),
        ),
        (
            "profile without hash",
            Box::new(|v| {
                v["build"]["profile"] = serde_json::json!({"id":"p","version":"1"});
            }),
        ),
    ];
    for (name, edit) in cases {
        match manifest_with(edit) {
            Err(EngineError::InvalidFile { file, .. }) => {
                assert_eq!(file, "manifest.json", "{name}")
            }
            other => panic!("{name}: expected InvalidFile, got {other:?}"),
        }
    }
}

#[test]
fn manifest_optional_parts_are_accepted() {
    manifest_with(|v| {
        v["build"] = serde_json::json!({"mode":"llm-profile","profile":{"id":"p","version":"1","hash":"h"},
            "inflectionRule":{"id":"r","version":"1","extra":true},
            "thresholdConfirmations":[{"threshold":0.8,"model":"m","space":"s"}]});
        v["package"]["requires"] = serde_json::json!([{"ref":"base","version":"1"}]);
        v["sources"][0]["original"]["importSettings"] = serde_json::json!({"k":1});
    }).unwrap();
    manifest_with(|v| {
        v.as_object_mut().unwrap().remove("build");
    })
    .unwrap();
}

#[test]
fn load_graph_reads_edge_rows() {
    let mut e = Engine::new();
    e.open_package(&fixture()).unwrap();
    assert_eq!(e.load_graph(&fixture()).unwrap().rows, 1);
    let r = &e.graph_edges()[0];
    assert_eq!(r.from, "ex-00000001-n");
    assert_eq!(r.to, EdgeTarget::Id("ex-00000002-n".into()));
    assert_eq!(r.rel_type, "similar");
    assert_eq!(r.confidence_score, Some(0.6));
    assert_eq!(r.sources.as_ref().unwrap()[0].source_id, "src-sample");
}

fn graph_with(json: &str) -> Result<usize, EngineError> {
    let dir = scratch("graph-edit");
    fs::write(dir.join("graph.json"), json).unwrap();
    let mut e = Engine::new();
    e.open_package(&dir).unwrap();
    e.load_graph(&dir).map(|g| g.rows)
}

#[test]
fn graph_accepts_value_targets_ctx_and_period() {
    let n = graph_with(r#"{"edges":[
        {"from":"a","to":{"value":3,"unit":"m","datatype":"int"},"relType":"height","ctx":["edo"],"period":{"from":"1603","to":"1868"},"status":"confirmed"},
        {"from":"a","to":"b","relType":"similar"}]}"#).unwrap();
    assert_eq!(n, 2);
    assert_eq!(graph_with(r#"{"edges":[]}"#).unwrap(), 0);
}

#[test]
fn graph_schema_violations_are_rejected() {
    let cases = [
        ("missing relType", r#"{"edges":[{"from":"a","to":"b"}]}"#),
        ("no edges key", r#"{}"#),
        (
            "bad status",
            r#"{"edges":[{"from":"a","to":"b","relType":"r","status":"maybe"}]}"#,
        ),
        (
            "bad method",
            r#"{"edges":[{"from":"a","to":"b","relType":"r","method":"Guess"}]}"#,
        ),
        (
            "LLMBasedProposal in graph",
            r#"{"edges":[{"from":"a","to":"b","relType":"r","method":"LLMBasedProposal","status":"proposed","confidenceScore":0.5}]}"#,
        ),
        (
            "proposed without confidenceScore",
            r#"{"edges":[{"from":"a","to":"b","relType":"r","status":"proposed"}]}"#,
        ),
        (
            "confidenceScore above 1",
            r#"{"edges":[{"from":"a","to":"b","relType":"r","confidenceScore":1.5}]}"#,
        ),
        (
            "bad attestation",
            r#"{"edges":[{"from":"a","to":"b","relType":"r","attestation":"rumor"}]}"#,
        ),
        (
            "value target without unit",
            r#"{"edges":[{"from":"a","to":{"value":1},"relType":"r"}]}"#,
        ),
        (
            "source without sourceId",
            r#"{"edges":[{"from":"a","to":"b","relType":"r","sources":[{"agrees":true}]}]}"#,
        ),
        ("not json", "edges"),
    ];
    for (name, json) in cases {
        match graph_with(json) {
            Err(EngineError::InvalidFile { file, .. }) => assert_eq!(file, "graph.json", "{name}"),
            other => panic!("{name}: expected InvalidFile, got {other:?}"),
        }
    }
}

#[test]
fn failed_graph_load_keeps_the_previous_rows() {
    let dir = scratch("graph-keep");
    let mut e = Engine::new();
    e.open_package(&dir).unwrap();
    assert_eq!(e.load_graph(&dir).unwrap().rows, 1);
    fs::write(dir.join("graph.json"), r#"{"edges":[{"from":"a"}]}"#).unwrap();
    assert!(e.load_graph(&dir).is_err());
    assert_eq!(e.graph_edges().len(), 1);
}

#[test]
fn missing_graph_file_is_an_error() {
    let dir = scratch("graph-missing");
    fs::remove_file(dir.join("graph.json")).unwrap();
    let mut e = Engine::new();
    e.open_package(&dir).unwrap();
    assert!(matches!(e.load_graph(&dir), Err(EngineError::Io(_))));
}

#[test]
fn load_ground_is_lazy_and_reads_lines_on_demand() {
    let mut e = Engine::new();
    e.open_package(&fixture()).unwrap();
    assert!(e.load_ground(&fixture()).unwrap().available);
    let l = e.ground_line(0).unwrap();
    assert_eq!(l.source_id, "src-sample");
    assert_eq!(l.text, "\u{592a}\u{967d}\u{5149}\u{767a}\u{96fb}"); // same text as the fixture line
    assert_eq!(l.location.kind, "row");
    // the target id "ex-n1" is not in any dictionary; L0 only reads, so that is fine
    assert_eq!(l.targets[0].id, "ex-n1");
    assert!(e.ground_line(1).is_err());
}

#[test]
fn absent_ground_file_is_normal() {
    let dir = scratch("noground");
    fs::remove_file(dir.join("ground.jsonl")).unwrap();
    let mut e = Engine::new();
    let info = e.open_package(&dir).unwrap();
    assert!(!info.present.contains(&roles::GROUND));
    assert!(!e.load_ground(&dir).unwrap().available);
}

#[test]
fn bad_ground_lines_are_reported_only_when_read() {
    let dir = scratch("ground-bad");
    let good = fs::read_to_string(dir.join("ground.jsonl")).unwrap();
    let bad_hash = good.replace("54d60892", "XYZ");
    let missing = r#"{"sourceId":"s","location":{"kind":"row","value":"2"},"text":"t"}"#;
    fs::write(
        dir.join("ground.jsonl"),
        format!("{good}\n{bad_hash}\n{missing}\n"),
    )
    .unwrap();
    let mut e = Engine::new();
    e.open_package(&dir).unwrap();
    assert!(e.load_ground(&dir).unwrap().available); // loading does not check lines
    assert!(e.ground_line(0).is_ok());
    assert!(invalid(e.ground_line(1).unwrap_err(), "ground.jsonl line 2").contains("sha256"));
    invalid(e.ground_line(2).unwrap_err(), "ground.jsonl line 3");
}

#[test]
fn reopening_a_package_drops_what_the_old_one_loaded() {
    let mut e = Engine::new();
    e.open_package(&fixture()).unwrap();
    e.load_graph(&fixture()).unwrap();
    e.load_ground(&fixture()).unwrap();
    e.open_package(&fixture()).unwrap();
    assert!(e.graph_edges().is_empty());
    assert!(e.ground_line(0).is_err());
}

#[test]
fn only_a_4_x_vect_dictionary_is_opened() {
    let unknown = |edit: &dyn Fn(&mut serde_json::Value)| match manifest_with(edit) {
        Err(EngineError::UnknownFormat { format, version }) => (format, version),
        other => panic!("expected UnknownFormat, got {other:?}"),
    };
    let pair = |f: &str, v: &str| (f.to_string(), v.to_string());
    assert_eq!(
        unknown(&|v| {
            v.as_object_mut().unwrap().remove("format");
        }),
        pair("-", "4.0")
    );
    assert_eq!(
        unknown(&|v| v["format"] = "other".into()),
        pair("other", "4.0")
    );
    for version in ["5.0", "4", "4.", "4.x", "4.1.2", "14.0"] {
        assert_eq!(
            unknown(&|v| v["formatVersion"] = version.into()),
            pair("vect-dictionary", version)
        );
    }
    assert_eq!(
        unknown(&|v| v["formatVersion"] = 4.into()),
        pair("vect-dictionary", "4")
    );
    assert_eq!(
        unknown(&|v| v["formatVersion"] = serde_json::json!(4.0)),
        pair("vect-dictionary", "4.0")
    );
    // the marker comes first: a future format with another shape is not reported as a parse error
    assert_eq!(
        unknown(&|v| *v = serde_json::json!({"format": "vect-dictionary", "formatVersion": "5.0"})),
        pair("vect-dictionary", "5.0")
    );
}

#[test]
fn a_later_4_x_with_unknown_keys_opens() {
    manifest_with(|v| {
        v["formatVersion"] = "4.12".into();
        v["later"] = 1.into();
        v["package"]["owner"] = "x".into();
        v["sources"][0]["meta"]["later"] = 1.into();
        v["lexicons"][0]["later"] = 1.into();
    })
    .unwrap();
}

#[test]
fn another_folder_than_the_opened_one_is_refused() {
    let (dir, other) = (scratch("opened"), scratch("other"));
    let mut e = Engine::new();
    // without a package that is the error, even for a folder that is not there
    let missing = dir.join("missing");
    assert_eq!(
        e.spaces(&missing).err(),
        Some(EngineError::PackageNotOpened)
    );
    e.open_package(&dir).unwrap();
    let got = [
        e.spaces(&other).err(),
        e.load_vectors(&other, "s").err(),
        e.load_graph(&other).err(),
        e.load_ground(&other).err(),
        e.check_ground(&other).err(),
    ];
    for g in got {
        assert_eq!(g.map(|g| g.code()), Some("FolderMismatch"));
    }
    // the same folder written another way is accepted
    let again = dir.join("..").join(dir.file_name().unwrap());
    assert_eq!(e.load_graph(&again).unwrap().rows, 1);
}

#[test]
fn a_folder_replaced_under_the_same_path_still_loads() {
    let dir = scratch("replaced");
    let mut e = Engine::new();
    e.open_package(&dir).unwrap();
    let new = scratch("replacement");
    fs::rename(&dir, new.with_extension("old")).unwrap();
    fs::rename(&new, &dir).unwrap();
    assert_eq!(e.load_graph(&dir).unwrap().rows, 1);
}

#[test]
fn present_finds_files_with_a_prefix() {
    let dir = scratch("present");
    let names = [
        ("ex.s.vec.json", roles::VEC_META),
        ("ex.s.vec.safetensors", roles::VEC_DATA),
        ("ex.carryover.json", roles::CARRYOVER),
        ("ex.guidance.json", roles::GUIDANCE_JSON),
        ("report.template.json", roles::TEMPLATE),
        ("ex.decomp.json", roles::DECOMP),
        ("ex.exceptions.json", roles::EXCEPTIONS),
        ("ex.corrections.json", roles::CORRECTIONS),
    ];
    let before = Engine::new().open_package(&dir).unwrap().present;
    for (name, role) in &names {
        assert!(!before.contains(role), "{name}");
        fs::write(dir.join(name), "{}").unwrap();
    }
    let present = Engine::new().open_package(&dir).unwrap().present;
    for (name, role) in &names {
        assert!(present.contains(role), "{name}");
    }
}

#[test]
fn of_overlapping_opens_the_one_asked_for_last_wins() {
    let (first_dir, second_dir) = (scratch("first"), scratch("second"));
    let mut e = Engine::new();
    let order = e.open_order();
    let (first, second) = (order.next_ticket(), order.next_ticket());
    // the second call is read first
    e.store_package(second, Opened::from_dir(&second_dir).unwrap())
        .unwrap();
    let late = e.store_package(first, Opened::from_dir(&first_dir).unwrap());
    assert_eq!(late, Err(EngineError::PackageChanged));
    assert!(e.load_graph(&second_dir).is_ok());
    assert!(e.load_graph(&first_dir).is_err());
    // in call order both are stored, one after the other
    let (third, fourth) = (order.next_ticket(), order.next_ticket());
    e.store_package(third, Opened::from_dir(&first_dir).unwrap())
        .unwrap();
    e.store_package(fourth, Opened::from_dir(&second_dir).unwrap())
        .unwrap();
}
