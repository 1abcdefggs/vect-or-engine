// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! Editor-side runtime settings. NOT stored in the package (intent.json is the author's default only).
use crate::ids::DictId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RuntimeSettings {
    /// D_on. `None` = all dictionaries on (default, G-1).
    pub dictionaries_on: Option<Vec<DictId>>,
    /// w_d: only affects display order. Whether 0 drops a dictionary is undecided.
    pub dictionary_weights: BTreeMap<DictId, f32>,
}

impl RuntimeSettings {
    pub fn is_on(&self, d: &DictId) -> bool {
        self.dictionaries_on.as_ref().map_or(true, |v| v.contains(d))
    }
}
