// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! manifest.json is the root: open_package reads it first and decides which other loaders may run.
//! There is no separate audit file in v4: provenance lives in manifest sources[] and build.
use crate::error::{EngineError, Result};
use crate::ids::{roles::*, FileRole};
use crate::unknown::{self, Unknown};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// manifest.json as defined by vect-or-generate schemas/v4/manifest.schema.json.
/// Required keys are plain fields. Unknown keys are accepted here and in every part, and named in
/// `PackageInfo::unknown_fields`. WHY: a package of a later 4.x must still open; the strict check is kb4 in
/// vect-or-generate.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// Always "vect-dictionary" (checked before the rest of the file is read).
    pub format: String,
    /// "4.<digits>".
    #[serde(rename = "formatVersion")]
    pub format_version: String,
    pub package: PackageMeta,
    /// minItems 1. `file` is the dictionary file name inside the package.
    pub lexicons: Vec<LexiconDecl>,
    /// Sources (WordNet name/version, ConceptNet license...). Survives shared export (L0-1).
    pub sources: Vec<SourceDecl>,
    pub distribution: Distribution,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<Build>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PackageMeta {
    #[serde(rename = "@id")]
    pub id: String,
    pub label: String,
    pub version: String,
    pub license: String,
    pub email: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// minItems 1 when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requires: Option<Vec<PackageRef>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PackageRef {
    #[serde(rename = "ref")]
    pub reference: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LexiconDecl {
    pub lexicon: LexiconRef,
    pub file: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LexiconRef {
    #[serde(rename = "ref")]
    pub reference: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceDecl {
    pub id: String,
    pub meta: SourceMeta,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos_tagset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<SourceOriginal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetched: Option<SourceFetched>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SourceMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub citation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub creator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceOriginal {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
    /// 64 lowercase hex digits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// Must be a JSON object when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub import_settings: Option<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceFetched {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Distribution {
    Shareable,
    Personal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildMode {
    #[serde(rename = "normal")]
    Normal,
    #[serde(rename = "llm-profile")]
    LlmProfile,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Build {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<BuildMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<BuildProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer_map_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inflection_rule: Option<InflectionRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold_confirmations: Option<Vec<ThresholdConfirmation>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildProfile {
    pub id: String,
    pub version: String,
    pub hash: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InflectionRule {
    pub id: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThresholdConfirmation {
    pub threshold: f64,
    pub model: String,
    pub space: String,
}

impl Manifest {
    /// The checks JSON structure alone cannot express (minItems, pattern, type object).
    fn check(&self) -> std::result::Result<(), String> {
        if self.lexicons.is_empty() {
            return Err("lexicons: at least 1 item is required".into());
        }
        if let Some(r) = &self.package.requires {
            if r.is_empty() {
                return Err("package.requires: at least 1 item is required when present".into());
            }
        }
        for (i, s) in self.sources.iter().enumerate() {
            let Some(o) = &s.original else { continue };
            if let Some(h) = &o.sha256 {
                if !is_sha256_hex(h) {
                    return Err(format!(
                        "sources[{i}].original.sha256: expected 64 lowercase hex digits"
                    ));
                }
            }
            if let Some(v) = &o.import_settings {
                if !v.is_object() {
                    return Err(format!(
                        "sources[{i}].original.importSettings: expected an object"
                    ));
                }
            }
        }
        Ok(())
    }
}

/// `^[0-9a-f]{64}$`
pub(crate) fn is_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Parses one package file; the error names the file, never the (possibly large) content.
pub(crate) fn parse_json<T: serde::de::DeserializeOwned>(file: &str, bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|e| EngineError::InvalidFile {
        file: file.to_string(),
        reason: e.to_string(),
    })
}

const FORMAT: &str = "vect-dictionary";

/// WHY before the typed parse: a future format must report UnknownFormat, not a parse error about its fields.
fn check_marker(bytes: &[u8]) -> Result<()> {
    let v: serde_json::Value = parse_json(MANIFEST.as_str(), bytes)?;
    let text = |key: &str| match v.get(key) {
        None => "-".to_string(),
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    };
    let (format, version) = (text("format"), text("formatVersion"));
    let minor = version.strip_prefix("4.").unwrap_or("");
    // WHY a string only: the number 4.0 reads as "4.0" but would then fail the typed parse as InvalidFile.
    let is_text = v
        .get("formatVersion")
        .is_some_and(serde_json::Value::is_string);
    if format == FORMAT && is_text && !minor.is_empty() && minor.bytes().all(|b| b.is_ascii_digit())
    {
        Ok(())
    } else {
        Err(EngineError::UnknownFormat { format, version })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PackageInfo {
    pub manifest: Manifest,
    /// Roles whose files exist in this package (a shared export may lack ground.jsonl).
    pub present: Vec<FileRole>,
    /// Fields of manifest.json that the format does not list: `manifest.json: <path>`.
    #[serde(rename = "unknownFields", default)]
    pub unknown_fields: Vec<String>,
}

/// Opens one file. Encryption (.venc) is per file, not per layer (ADR-0001), so it lives here.
pub trait FileSource: Send + Sync {
    fn read(&self, role: &FileRole, name: &str) -> Result<Vec<u8>>;
    fn exists(&self, role: &FileRole, name: &str) -> bool;
}

pub struct DirSource {
    pub root: PathBuf,
}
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
            && rel
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)));
        if plain {
            Ok(self.root.join(rel))
        } else {
            Err(EngineError::UnsafePath(name.to_string()))
        }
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

/// Names of the files directly in `dir`.
fn file_names(dir: &Path) -> Result<Vec<String>> {
    let io = |e: std::io::Error| EngineError::Io(e.to_string());
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(io)? {
        let entry = entry.map_err(io)?;
        if entry.path().is_file() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    Ok(names)
}

/// Reads manifest.json first and checks it against the v4 schema. Other loaders are allowed only after this succeeds
/// (`Engine` enforces that). The registry lives outside the package, so it is never listed in `present`.
pub fn open_package(dir: &Path) -> Result<PackageInfo> {
    let src = DirSource {
        root: dir.to_path_buf(),
    };
    let bytes = src.read(&MANIFEST, MANIFEST.as_str())?;
    check_marker(&bytes)?;
    let manifest: Manifest = parse_json(MANIFEST.as_str(), &bytes)?;
    manifest
        .check()
        .map_err(|reason| EngineError::InvalidFile {
            file: MANIFEST.as_str().to_string(),
            reason,
        })?;

    let mut found = Unknown::new(MANIFEST.as_str());
    found.scan(&unknown::MANIFEST, &bytes);

    let mut present = vec![MANIFEST];
    if manifest
        .lexicons
        .iter()
        .any(|l| src.exists(&LEXICON, &l.file))
    {
        present.push(LEXICON);
    }
    // wn.json / ext.wn.json names come from the manifest and the registry is outside.
    for role in [GROUND, MAP, GRAPH, INTENT] {
        if src.exists(&role, role.as_str()) {
            present.push(role);
        }
    }
    // WHY by ending: these are named `<id>.<role>` (`<id>.<space>.vec.json`, `<name>.template.json`; 04-04 M-4).
    let files = file_names(dir)?;
    for role in [
        DECOMP,
        VEC_DATA,
        VEC_META,
        GUIDANCE_JSON,
        TEMPLATE,
        CARRYOVER,
        EXCEPTIONS,
        CORRECTIONS,
    ] {
        let ending = format!(".{}", role.as_str());
        if files.iter().any(|f| f.ends_with(&ending)) {
            present.push(role);
        }
    }
    Ok(PackageInfo {
        manifest,
        present,
        unknown_fields: found.finish(),
    })
}
