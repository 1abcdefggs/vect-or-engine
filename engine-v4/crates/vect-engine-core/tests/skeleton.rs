// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! Skeleton behaviour tests: decided rules are real, undecided/unwritten parts report their state.
use vect_engine_core::ids::{layers, stages, LayerId};
use vect_engine_core::settings::RuntimeSettings;
use vect_engine_core::vectors::{Fingerprint, ModelRef, Query, Roles, SpaceInfo, VectorSpace};
use vect_engine_core::{Engine, EngineError};

fn fp() -> Fingerprint {
    Fingerprint {
        revision: "h1".into(),
        pooling: "mean".into(),
        normalize: true,
        metric: "cosine".into(),
        prefix: "query: ".into(),
        dim: 3,
        dtype: "f16".into(),
    }
}
fn check(f: Fingerprint, len: usize) -> Result<(), EngineError> {
    let info = SpaceInfo {
        space: "s".into(),
        model: ModelRef {
            id: "e5".into(),
            hf_id: None,
            revision: "h1".into(),
        },
        dimensions: 3,
        storage_dtype: "float32".into(),
        pooling: "mean".into(),
        normalize: true,
        metric: "cosine".into(),
        roles: Roles {
            query: "query: ".into(),
            passage: String::new(),
        },
        ..Default::default()
    };
    let space = VectorSpace::new(info, vec![], vec![]).unwrap();
    space.check_query(&Query {
        fingerprint: &f,
        vectors: &[vec![0.0; len]],
    })
}

#[test]
fn fingerprint_match_passes() {
    assert!(check(fp(), 3).is_ok());
}
#[test]
fn fingerprint_mismatch_lists_all_differing_fields() {
    let mut f = fp();
    f.pooling = "cls".into();
    f.prefix = "".into();
    assert_eq!(
        check(f, 3),
        Err(EngineError::FingerprintMismatch(vec!["pooling", "prefix"]))
    );
}
#[test]
fn metric_mismatch_is_rejected() {
    let mut f = fp();
    f.metric = "dot".into();
    assert_eq!(
        check(f, 3),
        Err(EngineError::FingerprintMismatch(vec!["metric"]))
    );
}
#[test]
fn dimension_mismatch_is_an_error() {
    assert_eq!(
        check(fp(), 4),
        Err(EngineError::DimensionMismatch { want: 3, got: 4 })
    );
}
#[test]
fn queries_before_open_package_say_so() {
    let e = Engine::new();
    assert_eq!(e.kb_info().unwrap_err(), EngineError::PackageNotOpened);
}
#[test]
fn provisional_layers_report_provisional_not_unimplemented() {
    let e = Engine::new();
    let target = vect_engine_core::rules::RuleTarget {
        text: "x".into(),
        node: None,
    };
    assert!(matches!(
        e.check_rules(&target),
        Err(EngineError::Provisional(_))
    ));
    assert!(matches!(e.rank(vec![]), Err(EngineError::Provisional(_))));
    assert!(matches!(
        e.fill_template("t", &[]),
        Err(EngineError::Provisional(_))
    ));
}
#[test]
fn ids_are_open_not_closed() {
    assert_eq!(layers::L10.as_str(), "L10");
    assert_ne!(LayerId::new("L11"), layers::L10); // new layers need no code change
    assert_eq!(stages::DEFAULT_ORDER.len(), 10);
}
#[test]
fn dictionaries_default_to_all_on() {
    let s = RuntimeSettings::default();
    assert!(s.is_on(&vect_engine_core::ids::DictId::new("any")));
}
