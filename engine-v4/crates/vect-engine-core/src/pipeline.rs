// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! Inference flow. Module 0 = straight run of built-in stages; interceptors attach only when asked.
use crate::error::{EngineError, Result};
use crate::graph::Path;
use crate::ids::{stages, CommonId, NodeRef, StageId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ranked {
    pub node: NodeRef,
    pub common: Option<CommonId>,
    pub score: f32,
    /// Per-layer score breakdown (L10 kb4: show the breakdown in the result).
    pub breakdown: BTreeMap<String, f32>,
    pub paths: Vec<Path>,
}

#[derive(Default)]
pub struct InferContext {
    pub text: String,
    pub ranked: Vec<Ranked>,
}

pub trait Stage: Send + Sync {
    fn id(&self) -> StageId;
    fn run(&self, cx: &mut InferContext) -> Result<()>;
}

/// Optional hook around a stage. Absent by default (zero overhead on the Module 0 path).
pub trait Interceptor: Send + Sync {
    fn before(&self, _stage: &StageId, _cx: &mut InferContext) {}
    fn after(&self, _stage: &StageId, _cx: &mut InferContext) {}
}

#[derive(Default)]
pub struct Pipeline {
    pub order: Vec<StageId>,
    pub interceptors: Vec<Box<dyn Interceptor>>,
}

impl Pipeline {
    pub fn builtin() -> Self {
        Self {
            order: stages::DEFAULT_ORDER.to_vec(),
            interceptors: vec![],
        }
    }
    pub fn run(&self, _cx: &mut InferContext) -> Result<()> {
        Err(EngineError::Unimplemented("infer"))
    }
}
