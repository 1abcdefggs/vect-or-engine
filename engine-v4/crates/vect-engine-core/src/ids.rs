// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! Open (registry-style) identifiers. Nothing here is a closed 0..9 enum.
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

macro_rules! open_id {
    ($name:ident) => {
        #[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub struct $name(Cow<'static, str>);
        impl $name {
            pub const fn builtin(s: &'static str) -> Self {
                Self(Cow::Borrowed(s))
            }
            pub fn new(s: impl Into<String>) -> Self {
                Self(Cow::Owned(s.into()))
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

open_id!(LayerId);
open_id!(FileRole);
open_id!(StageId);
open_id!(DictId);

pub mod layers {
    use super::LayerId;
    pub const L0: LayerId = LayerId::builtin("L0"); // Ground
    pub const L1: LayerId = LayerId::builtin("L1"); // Lemma
    pub const L2: LayerId = LayerId::builtin("L2"); // Morph
    pub const L3: LayerId = LayerId::builtin("L3"); // Syntax
    pub const L4: LayerId = LayerId::builtin("L4"); // Sense
    pub const L5: LayerId = LayerId::builtin("L5"); // Taxonomy
    pub const L6: LayerId = LayerId::builtin("L6"); // Vector
    pub const L7: LayerId = LayerId::builtin("L7"); // Guidance (PROVISIONAL shape)
    pub const L8: LayerId = LayerId::builtin("L8"); // Relation
    pub const L9: LayerId = LayerId::builtin("L9"); // Template (PROVISIONAL shape)
    pub const L10: LayerId = LayerId::builtin("L10"); // Intent (PROVISIONAL shape)
}

/// File roles = the names used in the package table. Same strings as spec/after.json.
pub mod roles {
    use super::FileRole;
    pub const MANIFEST: FileRole = FileRole::builtin("manifest.json");
    pub const MANIFEST_AUDIT: FileRole = FileRole::builtin("manifest.audit.json");
    pub const LEXICON: FileRole = FileRole::builtin("wn.json");
    pub const LEXICON_EXT: FileRole = FileRole::builtin("ext.wn.json");
    pub const GROUND: FileRole = FileRole::builtin("ground.jsonl");
    pub const MAP: FileRole = FileRole::builtin("map.json");
    pub const GRAPH: FileRole = FileRole::builtin("graph.json");
    pub const DECOMP: FileRole = FileRole::builtin("decomp.json");
    pub const VEC_DATA: FileRole = FileRole::builtin("vec.safetensors");
    pub const VEC_META: FileRole = FileRole::builtin("vec.json");
    pub const GUIDANCE_JSON: FileRole = FileRole::builtin("guidance.json");
    pub const TEMPLATE: FileRole = FileRole::builtin("template.json");
    pub const INTENT: FileRole = FileRole::builtin("intent.json");
    pub const CARRYOVER: FileRole = FileRole::builtin("carryover.json");
    pub const EXCEPTIONS: FileRole = FileRole::builtin("exceptions.json");
    pub const CORRECTIONS: FileRole = FileRole::builtin("corrections.json");
    pub const REGISTRY: FileRole = FileRole::builtin("registry");
}

pub mod stages {
    use super::StageId;
    pub const PRE: StageId = StageId::builtin("pre");
    pub const S0: StageId = StageId::builtin("0");
    pub const S0B: StageId = StageId::builtin("0b");
    pub const S1: StageId = StageId::builtin("1");
    pub const S2: StageId = StageId::builtin("2");
    pub const S3: StageId = StageId::builtin("3");
    pub const S4: StageId = StageId::builtin("4");
    pub const S5: StageId = StageId::builtin("5");
    pub const S6: StageId = StageId::builtin("6");
    pub const S7: StageId = StageId::builtin("7");
    /// Default order. A registry may insert more stages; this is only the built-in sequence.
    pub const DEFAULT_ORDER: [StageId; 10] = [PRE, S0, S0B, S1, S2, S3, S4, S5, S6, S7];
}

/// Common ID C: ILI as-is, otherwise vc:<namespace>:<number>.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CommonId {
    Ili(String),
    Vc { namespace: String, number: String },
}

/// External authority ID X = (system, id, version). Never becomes a C.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ExternalId {
    pub system: String,
    pub id: String,
    pub version: String,
}

/// A node inside one dictionary (entry / sense / synset).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeRef {
    pub dict: DictId,
    pub local_id: String,
}
