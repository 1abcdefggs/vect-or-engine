// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L0. Source info always comes from manifest.sources; ground.jsonl adds fragments only when present.
use crate::error::{EngineError, Result};
use crate::package::{is_sha256_hex, parse_json, DirSource, SourceDecl};
use crate::unknown::{self, Unknown};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// One line of ground.jsonl (ground-line.schema.json).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroundLine {
    pub source_id: String,
    pub location: GroundLocation,
    pub text: String,
    /// Hash of the UTF-8 bytes of `text` (04-04 L0-2). Only the 64-hex form is checked here.
    pub sha256: String,
    pub targets: Vec<GroundTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retrieved_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroundLocation {
    pub kind: String,
    pub value: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroundTarget {
    pub id: String,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    pub source: SourceDecl,
    pub fragment: Option<GroundLine>,
}

const FILE_NAME: &str = "ground.jsonl";

/// What `load_ground` returns.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroundLoad {
    /// false when the package has no ground.jsonl.
    pub available: bool,
}

/// What `check_ground` returns.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroundCheck {
    /// Non-blank lines; 0 when the package has no ground.jsonl.
    pub lines: usize,
    /// `ground.jsonl: <path>`, over all lines.
    pub unknown_fields: Vec<String>,
}

/// (byte offset, content) of each non-blank line.
fn text_lines(bytes: &[u8]) -> impl Iterator<Item = (usize, &[u8])> {
    let mut start = 0usize;
    bytes
        .split(|b| *b == b'\n')
        .map(move |line| {
            let offset = start;
            start += line.len() + 1;
            (offset, line)
        })
        .filter(|(_, line)| !line.iter().all(u8::is_ascii_whitespace))
}

impl GroundCheck {
    /// Reads all of ground.jsonl in a package folder and names its unknown fields. Lines that are not valid are
    /// not reported: `Ground::line` does that. WHY apart from `load_ground`: it parses every line, which takes
    /// seconds on a large file, and only tools and tests need it.
    pub fn from_dir(dir: &Path) -> Result<GroundCheck> {
        let path = DirSource {
            root: dir.to_path_buf(),
        }
        .resolve(FILE_NAME)?;
        let bytes = if path.exists() {
            std::fs::read(path).map_err(|e| EngineError::Io(e.to_string()))?
        } else {
            Vec::new()
        };
        let lines: Vec<&[u8]> = text_lines(&bytes).map(|(_, line)| line).collect();
        // WHY parallel: lines are independent, and the set of names does not depend on their order.
        let found = lines
            .par_iter()
            .fold(
                || Unknown::new(FILE_NAME),
                |mut found, line| {
                    found.scan(&unknown::GROUND_LINE, line);
                    found
                },
            )
            .reduce(|| Unknown::new(FILE_NAME), Unknown::merge);
        Ok(GroundCheck {
            lines: lines.len(),
            unknown_fields: found.finish(),
        })
    }
}

#[derive(Default)]
pub struct Ground {
    pub available: bool,
    path: Option<PathBuf>,
    /// (byte offset, byte length) of each non-blank line. Lines are parsed only when asked for.
    index: Vec<(u64, usize)>,
}

impl Ground {
    /// Lazy: builds a line index only, no line is parsed. An absent file (shared export, L0-1) is normal:
    /// `available = false`. On an I/O error the previous state is kept.
    pub fn load(&mut self, path: &Path) -> Result<GroundLoad> {
        if !path.exists() {
            *self = Ground::default();
            return Ok(GroundLoad { available: false });
        }
        let bytes = std::fs::read(path).map_err(|e| EngineError::Io(e.to_string()))?;
        let index = text_lines(&bytes)
            .map(|(offset, line)| (offset as u64, line.len()))
            .collect();
        *self = Ground {
            available: true,
            path: Some(path.to_path_buf()),
            index,
        };
        Ok(GroundLoad { available: true })
    }

    pub fn len(&self) -> usize {
        self.index.len()
    }
    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// Reads and checks one line (0-based among non-blank lines). Whether `targets[].id` exists is not checked.
    pub fn line(&self, i: usize) -> Result<GroundLine> {
        let (offset, len) = *self.index.get(i).ok_or_else(|| EngineError::InvalidFile {
            file: FILE_NAME.into(),
            reason: format!("line {i} does not exist ({} lines)", self.index.len()),
        })?;
        let path = self
            .path
            .as_ref()
            .ok_or(EngineError::Unimplemented("ground not loaded"))?;
        let io = |e: std::io::Error| EngineError::Io(e.to_string());
        let mut f = std::fs::File::open(path).map_err(io)?;
        f.seek(SeekFrom::Start(offset)).map_err(io)?;
        let mut buf = vec![0u8; len];
        f.read_exact(&mut buf).map_err(io)?;
        let name = format!("{FILE_NAME} line {}", i + 1);
        let line: GroundLine = parse_json(&name, &buf)?;
        if !is_sha256_hex(&line.sha256) {
            return Err(EngineError::InvalidFile {
                file: name,
                reason: "sha256: expected 64 lowercase hex digits".into(),
            });
        }
        Ok(line)
    }

    pub fn provenance(&self, _source_ids: &[String]) -> Result<Vec<Provenance>> {
        Err(EngineError::Unimplemented("explain"))
    }
}
