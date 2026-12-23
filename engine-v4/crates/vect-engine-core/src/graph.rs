// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L8. EdgeRow is the shared row of map.json and graph.json (A is a subset of E).
use crate::concepts::ConceptIndex;
use crate::error::{EngineError, Result};
use crate::ids::NodeRef;
use crate::package::parse_json;
use crate::unknown::{self, Unknown};
use serde::{Deserialize, Serialize};

/// `to` of an edge: a node id, or a literal value with a unit (graph.schema.json).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum EdgeTarget {
    Id(String),
    Value(EdgeValue),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EdgeValue {
    pub value: serde_json::Value,
    pub unit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datatype: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Period {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeSource {
    pub source_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agrees: Option<bool>,
}

/// Values of the shared `state` definition (common.schema.json). Kept as open strings, validated on load,
/// so a new status or method is a schema change, not a code change in every consumer.
pub const STATUSES: &[&str] = &["proposed", "confirmed", "rejected"];
pub const METHODS: &[&str] = &[
    "LexicalMatching",
    "ManualMappingCuration",
    "EmbeddingBasedMatching",
    "LLMBasedMatching",
    "SemanticSimilarityThresholdMatching",
    "LLMBasedProposal",
];
pub const ATTESTATIONS: &[&str] = &["documented", "tradition", "unknown"];

/// The shared row of graph.json (and map.json: A is a subset of E).
/// Key set = graph.schema.json `propertyNames`; any other key is accepted, dropped and named in
/// `GraphLoad::unknown_fields`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeRow {
    pub from: String,
    pub to: EdgeTarget,
    pub rel_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ctx: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub period: Option<Period>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attestation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<EdgeSource>>,
    // ---- state (common.schema.json) ----
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence_score: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similarity_score: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub similarity_measure: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curation_rule: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl EdgeRow {
    /// Checks the schema rules that need more than the field types: enums, the 0..1 range,
    /// "proposed needs confidenceScore", and "graph.json never carries method = LLMBasedProposal".
    pub fn check(&self) -> std::result::Result<(), String> {
        let one_of = |name: &str, v: &Option<String>, allowed: &[&str]| match v {
            Some(x) if !allowed.contains(&x.as_str()) => {
                Err(format!("{name}: unknown value {x:?}"))
            }
            _ => Ok(()),
        };
        one_of("status", &self.status, STATUSES)?;
        one_of("method", &self.method, METHODS)?;
        one_of("attestation", &self.attestation, ATTESTATIONS)?;
        if self.method.as_deref() == Some("LLMBasedProposal") {
            return Err("method: LLMBasedProposal is allowed only in proposals and decomp, not in graph rows".into());
        }
        if let Some(c) = self.confidence_score {
            if !(0.0..=1.0).contains(&c) {
                return Err(format!("confidenceScore: {c} is outside 0..1"));
            }
        }
        if self.status.as_deref() == Some("proposed") && self.confidence_score.is_none() {
            return Err("confidenceScore is required when status is proposed".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Direction {
    Out,
    In,
    Both,
}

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
pub struct Path {
    pub steps: Vec<EdgeRow>,
}

/// What `load_graph` returns.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphLoad {
    pub rows: usize,
    /// `graph.json: <path>`.
    pub unknown_fields: Vec<String>,
}

#[derive(Deserialize)]
struct GraphFile {
    edges: Vec<EdgeRow>,
}

#[derive(Default)]
pub struct Graph {
    edges: Vec<EdgeRow>,
}

impl Graph {
    /// Replaces the rows with the content of graph.json. On any error the previous rows stay.
    /// Returns the number of rows and the unknown fields. (Node ids are not looked up here: L8 only reads.)
    pub fn load(&mut self, file: &str, bytes: &[u8]) -> Result<GraphLoad> {
        let parsed: GraphFile = parse_json(file, bytes)?;
        for (i, e) in parsed.edges.iter().enumerate() {
            e.check().map_err(|reason| EngineError::InvalidFile {
                file: file.to_string(),
                reason: format!("edges[{i}].{reason}"),
            })?;
        }
        self.edges = parsed.edges;
        let mut found = Unknown::new(file);
        found.scan(&unknown::GRAPH, bytes);
        Ok(GraphLoad {
            rows: self.edges.len(),
            unknown_fields: found.finish(),
        })
    }
    pub fn edges(&self) -> &[EdgeRow] {
        &self.edges
    }

    /// Walks body relations + graph.json rows; crosses dictionaries through C. Stops on cycles (compared by C).
    pub fn related(
        &self,
        _from: &NodeRef,
        _opts: &TraverseOpts,
        _concepts: &ConceptIndex,
    ) -> Result<Vec<Path>> {
        Err(EngineError::Unimplemented("related"))
    }
}
