// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! Conformance tests: the Rust `ENTRYPOINTS` table must agree with `spec/after.json`.
//!
//! The spec is read at test time from the workspace root, so the two sides cannot
//! drift apart silently. Each test asserts one rule and prints the mismatch on failure.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use vect_engine_core::entrypoints::{EntryPoint, Kind, Status, ENTRYPOINTS};

/// Path to the shared spec, resolved relative to this crate's manifest directory.
const SPEC_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../spec/after.json");

fn load_spec() -> Value {
    let text = std::fs::read_to_string(SPEC_PATH)
        .unwrap_or_else(|e| panic!("cannot read spec at {SPEC_PATH}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("spec is not valid JSON: {e}"))
}

/// Returns the `entrypoints` array of the spec.
fn spec_entrypoints(spec: &Value) -> &Vec<Value> {
    spec["entrypoints"]
        .as_array()
        .expect("spec.entrypoints must be an array")
}

/// Returns the spec's `files` array of ids.
fn spec_file_ids(spec: &Value) -> BTreeSet<String> {
    spec["files"]
        .as_array()
        .expect("spec.files must be an array")
        .iter()
        .map(|f| {
            f["id"]
                .as_str()
                .expect("spec file id must be a string")
                .to_string()
        })
        .collect()
}

/// Returns the spec's `engine_ignores` file ids.
fn spec_engine_ignores(spec: &Value) -> BTreeSet<String> {
    spec["engine_ignores"]
        .as_array()
        .expect("spec.engine_ignores must be an array")
        .iter()
        .map(|e| {
            e["file"]
                .as_str()
                .expect("engine_ignores.file must be a string")
                .to_string()
        })
        .collect()
}

/// Maps a Rust `Status` to the spec status string.
fn status_str(s: Status) -> &'static str {
    match s {
        Status::Decided => "decided",
        Status::Provisional => "provisional",
    }
}

/// Renders the symmetric difference of two sets for an assertion message.
fn symmetric_diff(a: &BTreeSet<String>, b: &BTreeSet<String>) -> String {
    let only_rust: Vec<&String> = a.difference(b).collect();
    let only_spec: Vec<&String> = b.difference(a).collect();
    format!("only in Rust: {only_rust:?}; only in spec: {only_spec:?}")
}

/// Builds the spec entrypoints keyed by their `napi` value.
fn spec_by_napi(spec: &Value) -> BTreeMap<String, &Value> {
    spec_entrypoints(spec)
        .iter()
        .map(|e| {
            let napi = e["napi"]
                .as_str()
                .expect("spec entrypoint napi must be a string")
                .to_string();
            (napi, e)
        })
        .collect()
}

/// Returns the spec `reads` of an entry as a set of strings.
fn spec_reads(entry: &Value) -> BTreeSet<String> {
    entry["reads"]
        .as_array()
        .expect("spec entrypoint reads must be an array")
        .iter()
        .map(|r| r.as_str().expect("reads item must be a string").to_string())
        .collect()
}

/// Returns the Rust `reads` of an entry as a set of role strings.
fn rust_reads(ep: &EntryPoint) -> BTreeSet<String> {
    ep.reads.iter().map(|r| r.as_str().to_string()).collect()
}

#[test]
fn entrypoint_names_match_spec_napi_set() {
    let spec = load_spec();
    let rust_names: BTreeSet<String> = ENTRYPOINTS.iter().map(|e| e.name.to_string()).collect();
    let spec_names: BTreeSet<String> = spec_entrypoints(&spec)
        .iter()
        .map(|e| {
            e["napi"]
                .as_str()
                .expect("napi must be a string")
                .to_string()
        })
        .collect();

    assert!(
        rust_names == spec_names,
        "ENTRYPOINTS names differ from spec napi values: {}",
        symmetric_diff(&rust_names, &spec_names)
    );
}

#[test]
fn load_entry_reads_match_spec_reads() {
    let spec = load_spec();
    let by_napi = spec_by_napi(&spec);

    for ep in ENTRYPOINTS.iter().filter(|e| e.kind == Kind::Load) {
        let spec_entry = by_napi
            .get(ep.name)
            .unwrap_or_else(|| panic!("Load entry `{}` has no spec entrypoint", ep.name));
        let rust = rust_reads(ep);
        let spec = spec_reads(spec_entry);
        assert!(
            rust == spec,
            "reads mismatch for `{}`: {}",
            ep.name,
            symmetric_diff(&rust, &spec)
        );
    }
}

#[test]
fn status_matches_spec_for_every_entry() {
    let spec = load_spec();
    let by_napi = spec_by_napi(&spec);

    let mut mismatches = Vec::new();
    for ep in ENTRYPOINTS {
        let spec_entry = match by_napi.get(ep.name) {
            Some(e) => e,
            None => {
                mismatches.push(format!("`{}`: missing from spec", ep.name));
                continue;
            }
        };
        let spec_status = spec_entry["status"]
            .as_str()
            .expect("spec status must be a string");
        let rust_status = status_str(ep.status);
        if rust_status != spec_status {
            mismatches.push(format!(
                "`{}`: Rust={rust_status}, spec={spec_status}",
                ep.name
            ));
        }
    }

    assert!(
        mismatches.is_empty(),
        "status mismatches between Rust and spec: {mismatches:?}"
    );
}

#[test]
fn every_spec_file_is_read_or_ignored() {
    let spec = load_spec();
    let spec_files = spec_file_ids(&spec);
    let ignored = spec_engine_ignores(&spec);

    let read_by_engine: BTreeSet<String> = ENTRYPOINTS
        .iter()
        .flat_map(|ep| ep.reads.iter().map(|r| r.as_str().to_string()))
        .collect();

    let unaccounted: Vec<&String> = spec_files
        .iter()
        .filter(|f| !read_by_engine.contains(*f) && !ignored.contains(*f))
        .collect();

    assert!(
        unaccounted.is_empty(),
        "spec files neither read by any ENTRYPOINTS entry nor listed in engine_ignores: {unaccounted:?}"
    );
}

/// Files removed in v4 because they are not part of the package (09-01 section 2).
const REMOVED_V4_FILES: [&str; 2] = ["manifest.audit.json", "ime.tsv"];

#[test]
fn package_file_count_matches_09_01() {
    // Count the spec files flagged as part of the package and compare with the
    // expected count recorded in the spec and with the 19 files of 09-01 section 2.
    let spec = load_spec();
    let in_package: Vec<String> = spec["files"]
        .as_array()
        .expect("spec.files must be an array")
        .iter()
        .filter(|f| f["in_package"].as_bool() == Some(true))
        .map(|f| {
            f["id"]
                .as_str()
                .expect("spec file id must be a string")
                .to_string()
        })
        .collect();
    let expected = spec["expected_package_files"]
        .as_u64()
        .expect("spec.expected_package_files must be an integer") as usize;

    assert_eq!(
        in_package.len(),
        expected,
        "in_package count {} differs from spec.expected_package_files {expected}: {in_package:?}",
        in_package.len()
    );
    assert_eq!(
        in_package.len(),
        19,
        "09-01 section 2 lists 19 package files, but the spec flags {}: {in_package:?}",
        in_package.len()
    );
}

#[test]
fn removed_v4_non_files_stay_removed() {
    // Also checks that every engine_ignores entry carries a non-empty reason.
    let spec = load_spec();
    let spec_files = spec_file_ids(&spec);

    for removed in REMOVED_V4_FILES {
        assert!(
            !spec_files.contains(removed),
            "removed v4 id `{removed}` must not be a spec file id"
        );
    }

    for ep in ENTRYPOINTS {
        let reads = rust_reads(ep);
        for removed in REMOVED_V4_FILES {
            assert!(
                !reads.contains(removed),
                "ENTRYPOINTS entry `{}` must not read removed v4 id `{removed}`",
                ep.name
            );
        }
    }

    for item in spec["engine_ignores"]
        .as_array()
        .expect("spec.engine_ignores must be an array")
    {
        let file = item["file"].as_str().unwrap_or("<no file>");
        let reason = item["reason"].as_str().unwrap_or("").trim();
        assert!(
            !reason.is_empty(),
            "engine_ignores entry `{file}` must have a non-empty reason"
        );
    }
}

#[test]
fn entrypoint_names_are_unique() {
    let mut seen = BTreeSet::new();
    let duplicates: Vec<&str> = ENTRYPOINTS
        .iter()
        .map(|e| e.name)
        .filter(|name| !seen.insert(*name))
        .collect();

    assert!(
        duplicates.is_empty(),
        "duplicate names in ENTRYPOINTS: {duplicates:?}"
    );
}
