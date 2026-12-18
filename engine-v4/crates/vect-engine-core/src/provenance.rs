// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L0. Source info always comes from manifest.sources; ground.jsonl adds fragments only when present.
use crate::error::{EngineError, Result};
use crate::package::SourceDecl;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GroundFragment { pub source_id: String, pub offset: u64, pub text: String }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Provenance { pub source: SourceDecl, pub fragment: Option<GroundFragment> }

#[derive(Default)]
pub struct Ground { pub available: bool }

impl Ground {
    /// Lazy: builds an offset index only. Absent file (shared export) => available = false, not an error.
    pub fn load(&mut self, _path: &std::path::Path) -> Result<bool> { Err(EngineError::Unimplemented("load_ground")) }
    pub fn provenance(&self, _source_ids: &[String]) -> Result<Vec<Provenance>> {
        Err(EngineError::Unimplemented("explain"))
    }
}
