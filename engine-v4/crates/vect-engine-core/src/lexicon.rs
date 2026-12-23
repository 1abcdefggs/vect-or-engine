// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L1-L5 body (wn.json + extends + carryover + corrections + decomp), loaded as one overlay chain.
use crate::error::{EngineError, Result};
use crate::ids::{DictId, NodeRef};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LexiconStats {
    pub dict: String,
    pub entries: u32,
    pub senses: u32,
    pub synsets: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub node: NodeRef,
    pub lemma: String,
    pub pos: String,
}

#[derive(Default)]
pub struct Lexicon {
    pub stats: Vec<LexiconStats>,
}

impl Lexicon {
    pub fn lookup(&self, _term: &str) -> Result<Vec<Reading>> {
        Err(EngineError::Unimplemented("lookup"))
    }
    pub fn prefix(&self, _term: &str, _limit: usize) -> Result<Vec<Reading>> {
        Err(EngineError::Unimplemented("prefix"))
    }
    /// Stage 0 + 0b: detect terms (Aho-Corasick, L1), then look up senses / synsets / hypernyms.
    pub fn analyze(&self, _text: &str) -> Result<Analysis> {
        Err(EngineError::Unimplemented("analyze"))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Analysis {
    pub spans: Vec<TermSpan>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TermSpan {
    pub start: usize,
    pub end: usize,
    pub readings: Vec<Reading>,
}

pub fn load_lexicon(_dict: &DictId, _path: &std::path::Path) -> Result<LexiconStats> {
    Err(EngineError::Unimplemented("load_lexicon"))
}
