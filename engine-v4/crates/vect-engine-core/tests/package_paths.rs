// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! DirSource must not read outside its root.
use vect_engine_core::ids::roles::MANIFEST;
use vect_engine_core::package::{DirSource, FileSource};
use vect_engine_core::EngineError;

fn src() -> DirSource {
    DirSource {
        root: std::env::temp_dir().join("vect-engine-v4-pkg-root"),
    }
}

#[test]
fn parent_dir_name_is_rejected() {
    for name in ["../secret.txt", "a/../../secret.txt", ".."] {
        assert_eq!(
            src().read(&MANIFEST, name),
            Err(EngineError::UnsafePath(name.into())),
            "{name}"
        );
        assert!(!src().exists(&MANIFEST, name), "{name}");
    }
}
#[test]
fn absolute_and_prefixed_names_are_rejected() {
    for name in [
        "/etc/passwd",
        "\\Windows\\win.ini",
        "C:/Windows/win.ini",
        "C:win.ini",
        "",
    ] {
        assert_eq!(
            src().read(&MANIFEST, name),
            Err(EngineError::UnsafePath(name.into())),
            "{name}"
        );
        assert!(!src().exists(&MANIFEST, name), "{name}");
    }
}
#[test]
fn plain_relative_name_resolves_under_root() {
    let s = src();
    assert_eq!(
        s.resolve("manifest.json").unwrap(),
        s.root.join("manifest.json")
    );
    assert_eq!(
        s.resolve("sub/dir/vec.json").unwrap(),
        s.root.join("sub").join("dir").join("vec.json")
    );
}
