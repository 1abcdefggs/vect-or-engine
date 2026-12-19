// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! manifest.json is the root: open_package reads it first and decides which other loaders may run.
//! There is no separate audit file in v4: provenance lives in manifest sources[] and build.
use crate::error::{EngineError, Result};
use crate::ids::FileRole;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub package_id: String,
    pub dictionaries: Vec<DictionaryDecl>,
    /// Sources (WordNet name/version, ConceptNet license...). Survives shared export (L0-1).
    pub sources: Vec<SourceDecl>,
    pub registry_deps: Vec<RegistryDep>,
    /// Per dictionary build record: mode and M_d API name/version.
    pub build: Vec<BuildRecord>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DictionaryDecl { pub id: String, pub version: String, pub extends: Option<String> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SourceDecl { pub id: String, pub name: String, pub version: String, pub license: Option<String> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RegistryDep { pub name: String, pub version: String, pub hash: String }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildRecord { pub dict: String, pub mode: String, pub api_name: Option<String>, pub api_version: Option<String> }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PackageInfo {
    pub manifest: Manifest,
    /// Roles whose files exist in this package (a shared export may lack ground.jsonl).
    pub present: Vec<FileRole>,
}

/// Opens one file. Encryption (.venc) is per file, not per layer (ADR-0001), so it lives here.
pub trait FileSource: Send + Sync {
    fn read(&self, role: &FileRole, name: &str) -> Result<Vec<u8>>;
    fn exists(&self, role: &FileRole, name: &str) -> bool;
}

pub struct DirSource { pub root: PathBuf }
impl DirSource {
    /// WHY: file names come from manifest.json, which a shared package controls. `PathBuf::join` replaces the
    /// root for an absolute name and follows `..`, so only plain relative components are accepted.
    /// Symlinks inside the package are not resolved here.
    /// `\` and `:` are rejected on every OS: on Linux they are ordinary characters, but a package built
    /// there can be opened on Windows, where they mean a separator and a drive prefix.
    pub fn resolve(&self, name: &str) -> Result<PathBuf> {
        let rel = Path::new(name);
        let plain = !name.is_empty()
            && !name.contains(['\\', ':', '\0'])
            && rel.components().all(|c| matches!(c, std::path::Component::Normal(_)));
        if plain { Ok(self.root.join(rel)) } else { Err(EngineError::UnsafePath(name.to_string())) }
    }
}
impl FileSource for DirSource {
    fn read(&self, _role: &FileRole, name: &str) -> Result<Vec<u8>> {
        std::fs::read(self.resolve(name)?).map_err(|e| EngineError::Io(e.to_string()))
    }
    fn exists(&self, _role: &FileRole, name: &str) -> bool {
        self.resolve(name).map(|p| p.exists()).unwrap_or(false)
    }
}

pub fn open_package(_dir: &Path) -> Result<PackageInfo> {
    Err(EngineError::Unimplemented("open_package"))
}
