// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L9 Template. PROVISIONAL: <name>.template.json shape is undecided.
use crate::error::{EngineError, Result};

/// PROVISIONAL placeholder.
pub type TemplateRaw = serde_json::Value;

#[derive(Default)]
pub struct Templates {}
impl Templates {
    pub fn load(&mut self, _t: &TemplateRaw) -> Result<usize> {
        Err(EngineError::Provisional("L9 template.json format"))
    }
    /// Stage 7: put ranked candidates and evidence into the slots. Never includes the inference profile (F9).
    pub fn fill(
        &self,
        _name: &str,
        _ranked: &[crate::pipeline::Ranked],
    ) -> Result<serde_json::Value> {
        Err(EngineError::Provisional("L9 fill"))
    }
}
