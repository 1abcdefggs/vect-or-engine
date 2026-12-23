// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L7 Guidance. PROVISIONAL: the shape of <id>.guidance.json is undecided; RulesRaw is a placeholder.
use crate::error::{EngineError, Result};
use crate::ids::NodeRef;
use serde::{Deserialize, Serialize};

/// PROVISIONAL placeholder. Replace when L7 is decided.
pub type RulesRaw = serde_json::Value;

/// Severity is decided (Q3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Severity {
    Violation,
    Warning,
    Info,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub rule_id: String,
    pub severity: Severity,
    pub target: String,
}

/// Stage 4 result: Phi = product over (1 - Violation), Pen = sum of Warning penalties.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuleOutcome {
    pub phi: f32,
    pub pen: f32,
    pub findings: Vec<Finding>,
}

/// What a rule is checked against. Carrying the node lets a rule use L8 relations
/// (e.g. contraindications) through the engine's graph; text alone could not.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuleTarget {
    pub text: String,
    /// The candidate's node, when the text comes from a dictionary candidate.
    pub node: Option<NodeRef>,
}

#[derive(Default)]
pub struct Rules {}
impl Rules {
    pub fn load(&mut self, _guidance: &RulesRaw, _exceptions: Option<&RulesRaw>) -> Result<usize> {
        Err(EngineError::Provisional("L7 guidance.json format"))
    }
    pub fn check(
        &self,
        _target: &RuleTarget,
        _graph: &crate::graph::Graph,
        _concepts: &crate::concepts::ConceptIndex,
    ) -> Result<RuleOutcome> {
        Err(EngineError::Provisional("L7 check"))
    }
}
