// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L8. EdgeRow is the shared row of map.json and graph.json (A is a subset of E).
use crate::concepts::ConceptIndex;
use crate::error::{EngineError, Result};
use crate::ids::{CommonId, ExternalId, NodeRef};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum EdgeTarget { Node(NodeRef), Common(CommonId), External(ExternalId), Value(String) }

/// proposed / confirmed ... kept open: new states may be added.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdgeStatus(pub String);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EdgeRow {
    pub id: String,
    pub s: NodeRef,
    /// Rel: WN-LMF relType or a registry-defined kind.
    pub r: String,
    pub t: EdgeTarget,
    pub ctx: Option<String>,
    /// record / tradition / inference / dissent
    pub q: Option<String>,
    pub src: Option<String>,
    pub conf: Option<f32>,
    pub status: EdgeStatus,
    pub method: Option<String>,
    pub by: Option<String>,
    pub at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Direction { Out, In, Both }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TraverseOpts {
    pub rel_types: Vec<String>,
    pub direction: Direction,
    pub depth: u8,
    /// Edges whose ctx (era / region) does not match are not walked (stage 3).
    pub ctx: Option<String>,
    pub q_filter: Vec<String>,
    /// Keep top-k per step instead of 1 (old 16.3).
    pub top_k_per_step: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Path { pub steps: Vec<EdgeRow> }

#[derive(Default)]
pub struct Graph {}

impl Graph {
    /// Walks body relations + graph.json rows; crosses dictionaries through C. Stops on cycles (compared by C).
    pub fn related(&self, _from: &NodeRef, _opts: &TraverseOpts, _concepts: &ConceptIndex) -> Result<Vec<Path>> {
        Err(EngineError::Unimplemented("related"))
    }
}
