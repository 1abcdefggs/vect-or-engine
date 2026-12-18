// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L6. One space per model. The fingerprint check is real (decided); search itself is a stub.
use crate::error::{EngineError, Result};
use crate::ids::NodeRef;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fingerprint {
    pub model_name: String,
    pub version_hash: String,
    pub quantization: String,
    pub prefix: String,
    pub dim: usize,
    pub metric: String,
}

impl Fingerprint {
    /// Names of the fields that differ. dim is not listed: check_query reports it as DimensionMismatch.
    /// WHY metric is here: the same vectors scored by cosine, dot or l2 give different scales, so a metric
    /// mismatch must stop the search like any other fingerprint field.
    pub fn diff(&self, other: &Fingerprint) -> Vec<&'static str> {
        let mut d = vec![];
        if self.model_name != other.model_name { d.push("model_name"); }
        if self.version_hash != other.version_hash { d.push("version_hash"); }
        if self.quantization != other.quantization { d.push("quantization"); }
        if self.prefix != other.prefix { d.push("prefix"); }
        if self.metric != other.metric { d.push("metric"); }
        d
    }
}

/// worker.js embeds the sentence and sends the vector together with its fingerprint.
#[derive(Clone, Debug, PartialEq)]
pub struct QueryVector { pub fingerprint: Fingerprint, pub data: Vec<f32> }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    pub node: NodeRef,
    pub space_id: String,
    /// Raw similarity inside this space. Scales differ per model; rank() aligns them.
    pub sim: f32,
}

pub struct VectorSpace { pub id: String, pub fingerprint: Fingerprint, pub count: usize, pub indexed: bool }

impl VectorSpace {
    pub fn check_query(&self, q: &QueryVector) -> Result<()> {
        let diff = self.fingerprint.diff(&q.fingerprint);
        if !diff.is_empty() { return Err(EngineError::FingerprintMismatch(diff)); }
        if q.data.len() != self.fingerprint.dim {
            return Err(EngineError::DimensionMismatch { want: self.fingerprint.dim, got: q.data.len() });
        }
        Ok(())
    }
    /// Stage 1. Checks the fingerprint, then k-NN inside this space.
    pub fn search(&self, q: &QueryVector, _top_k: usize) -> Result<Vec<Candidate>> {
        self.check_query(q)?;
        Err(EngineError::Unimplemented("search_space"))
    }
    /// M and efConstruction live in .vec.json (needed to reproduce the index).
    pub fn build_index(&mut self) -> Result<usize> { Err(EngineError::Unimplemented("build_index")) }
}
