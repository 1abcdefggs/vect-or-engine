// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L4 common-ID resolution. resolve: node -> C ; members_of: C -> nodes. (byC is renamed members_of.)
use crate::error::{EngineError, Result};
use crate::graph::EdgeRow;
use crate::ids::{CommonId, NodeRef};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ResolvedVia {
    BodyIli,
    MapExactMatch,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Resolution {
    Resolved {
        c: CommonId,
        via: ResolvedVia,
    },
    /// Valid state: the node stays standalone.
    Unresolved,
}

#[derive(Default)]
pub struct ConceptIndex {}

impl ConceptIndex {
    /// 1st: body synset.ili, 2nd: confirmed exactMatch row in map.json, else Unresolved.
    /// Rows with status = proposed are ignored.
    pub fn resolve(&self, _node: &NodeRef) -> Result<Resolution> {
        Err(EngineError::Unimplemented("resolve"))
    }
    pub fn members_of(&self, _c: &CommonId) -> Result<Vec<NodeRef>> {
        Err(EngineError::Unimplemented("members_of"))
    }
    /// map.json rows touching this node (A is a subset of E).
    pub fn mappings(&self, _node: &NodeRef) -> Result<Vec<EdgeRow>> {
        Err(EngineError::Unimplemented("mappings"))
    }
}
