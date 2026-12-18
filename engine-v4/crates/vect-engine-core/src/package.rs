// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! manifest.json is the root: open_package reads it first, verifies manifest.audit.json,
//! and decides which other loaders may run.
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
    pub audit_ok: Option<bool>,
}

/// Opens one file. Encryption (.venc) is per file, not per layer (ADR-0001), so it lives here.
pub trait FileSource: Send + Sync {
    fn read(&self, role: &FileRole, name: &str) -> Result<Vec<u8>>;
    fn exists(&self, role: &FileRole, name: &str) -> bool;
}

pub struct DirSource { pub root: PathBuf }
impl FileSource for DirSource {
    fn read(&self, _role: &FileRole, name: &str) -> Result<Vec<u8>> {
        std::fs::read(self.root.join(name)).map_err(|e| EngineError::Io(e.to_string()))
    }
    fn exists(&self, _role: &FileRole, name: &str) -> bool { self.root.join(name).exists() }
}

pub fn open_package(_dir: &Path) -> Result<PackageInfo> {
    Err(EngineError::Unimplemented("open_package"))
}
