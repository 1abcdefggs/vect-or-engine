// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L0. Source info always comes from manifest.sources; ground.jsonl adds fragments only when present.
use crate::error::{EngineError, Result};
use crate::package::{is_sha256_hex, parse_json, SourceDecl};
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// One line of ground.jsonl (ground-line.schema.json).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GroundLine {
    pub source_id: String,
    pub location: GroundLocation,
    pub text: String,
    /// Hash of the UTF-8 bytes of `text` (04-04 L0-2). Only the 64-hex form is checked here.
    pub sha256: String,
    pub targets: Vec<GroundTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub retrieved_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub revision: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundLocation { pub kind: String, pub value: String }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundTarget { pub id: String, pub path: String }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Provenance { pub source: SourceDecl, pub fragment: Option<GroundLine> }

const FILE_NAME: &str = "ground.jsonl";

#[derive(Default)]
pub struct Ground {
    pub available: bool,
    path: Option<PathBuf>,
    /// (byte offset, byte length) of each non-blank line. Lines are parsed only when asked for.
    index: Vec<(u64, usize)>,
}

impl Ground {
    /// Lazy: builds a line index only, no line is parsed. An absent file (shared export, L0-1) is normal:
    /// `Ok(false)` and `available = false`. On an I/O error the previous state is kept.
    pub fn load(&mut self, path: &Path) -> Result<bool> {
        if !path.exists() {
            *self = Ground::default();
            return Ok(false);
        }
        let bytes = std::fs::read(path).map_err(|e| EngineError::Io(e.to_string()))?;
        let mut index = Vec::new();
        let mut start = 0usize;
        for line in bytes.split(|b| *b == b'\n') {
            if !line.iter().all(u8::is_ascii_whitespace) { index.push((start as u64, line.len())); }
            start += line.len() + 1;
        }
        *self = Ground { available: true, path: Some(path.to_path_buf()), index };
        Ok(true)
    }

    pub fn len(&self) -> usize { self.index.len() }
    pub fn is_empty(&self) -> bool { self.index.is_empty() }

    /// Reads and checks one line (0-based among non-blank lines). Whether `targets[].id` exists is not checked.
    pub fn line(&self, i: usize) -> Result<GroundLine> {
        let (offset, len) = *self.index.get(i).ok_or_else(|| EngineError::InvalidFile {
            file: FILE_NAME.into(), reason: format!("line {i} does not exist ({} lines)", self.index.len()) })?;
        let path = self.path.as_ref().ok_or(EngineError::Unimplemented("ground not loaded"))?;
        let io = |e: std::io::Error| EngineError::Io(e.to_string());
        let mut f = std::fs::File::open(path).map_err(io)?;
        f.seek(SeekFrom::Start(offset)).map_err(io)?;
        let mut buf = vec![0u8; len];
        f.read_exact(&mut buf).map_err(io)?;
        let name = format!("{FILE_NAME} line {}", i + 1);
        let line: GroundLine = parse_json(&name, &buf)?;
        if !is_sha256_hex(&line.sha256) {
            return Err(EngineError::InvalidFile { file: name, reason: "sha256: expected 64 lowercase hex digits".into() });
        }
        Ok(line)
    }

    pub fn provenance(&self, _source_ids: &[String]) -> Result<Vec<Provenance>> {
        Err(EngineError::Unimplemented("explain"))
    }
}
