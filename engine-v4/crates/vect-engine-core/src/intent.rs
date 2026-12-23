// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L10 Intent. PROVISIONAL: per-layer weights vs per-dictionary w_d is undecided.
use crate::error::{EngineError, Result};
use crate::ids::LayerId;
use crate::settings::RuntimeSettings;
use std::collections::BTreeMap;

/// PROVISIONAL placeholder for intent.json.
pub type IntentRaw = serde_json::Value;

/// Weights only reorder results (O5). Keyed by open LayerId; the unit (alpha_L) is undecided.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayerWeights(pub BTreeMap<LayerId, f32>);

#[derive(Default)]
pub struct Intent {}
impl Intent {
    pub fn load(&mut self, _raw: &IntentRaw) -> Result<LayerWeights> {
        Err(EngineError::Provisional("L10 intent.json format"))
    }
    /// Stage 5. Where ranking lives (engine vs Editor) is undecided; engine is the proposal.
    pub fn rank(
        &self,
        _c: Vec<crate::pipeline::Ranked>,
        _w: &LayerWeights,
        _s: &RuntimeSettings,
    ) -> Result<Vec<crate::pipeline::Ranked>> {
        Err(EngineError::Provisional("L10 rank"))
    }
}
