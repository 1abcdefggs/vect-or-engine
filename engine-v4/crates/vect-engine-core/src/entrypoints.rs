// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! SSOT table of engine entry points. tests/conformance.rs compares it with spec/after.json,
//! so the file-format side and the engine side cannot drift apart silently.
use crate::ids::{roles::*, FileRole};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Load,
    Query,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Decided,
    Provisional,
}

pub struct EntryPoint {
    pub name: &'static str,
    pub kind: Kind,
    pub reads: &'static [FileRole],
    pub status: Status,
}

use Kind::*;
use Status::*;

pub static ENTRYPOINTS: &[EntryPoint] = &[
    EntryPoint {
        name: "open_package",
        kind: Load,
        reads: &[MANIFEST],
        status: Decided,
    },
    EntryPoint {
        name: "load_lexicon",
        kind: Load,
        reads: &[LEXICON, LEXICON_EXT, CARRYOVER, CORRECTIONS, DECOMP],
        status: Decided,
    },
    EntryPoint {
        name: "spaces",
        kind: Load,
        reads: &[VEC_META],
        status: Decided,
    },
    EntryPoint {
        name: "load_vectors",
        kind: Load,
        reads: &[VEC_DATA, VEC_META],
        status: Decided,
    },
    EntryPoint {
        name: "load_rules",
        kind: Load,
        reads: &[GUIDANCE_JSON, EXCEPTIONS],
        status: Provisional,
    },
    EntryPoint {
        name: "load_intent",
        kind: Load,
        reads: &[INTENT],
        status: Provisional,
    },
    EntryPoint {
        name: "load_templates",
        kind: Load,
        reads: &[TEMPLATE],
        status: Provisional,
    },
    EntryPoint {
        name: "load_mappings",
        kind: Load,
        reads: &[MAP],
        status: Decided,
    },
    EntryPoint {
        name: "load_graph",
        kind: Load,
        reads: &[GRAPH],
        status: Decided,
    },
    EntryPoint {
        name: "load_registry",
        kind: Load,
        reads: &[REGISTRY],
        status: Decided,
    },
    EntryPoint {
        name: "load_ground",
        kind: Load,
        reads: &[GROUND],
        status: Decided,
    },
    EntryPoint {
        name: "check_ground",
        kind: Load,
        reads: &[GROUND],
        status: Decided,
    },
    EntryPoint {
        name: "add_space",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "mix_rows",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "row_vectors",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "set_settings",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "build_index",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "kb_info",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "lookup",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "prefix",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "analyze",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "search_space",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "resolve",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "members_of",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "mappings",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "related",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "check_rules",
        kind: Query,
        reads: &[],
        status: Provisional,
    },
    EntryPoint {
        name: "rank",
        kind: Query,
        reads: &[],
        status: Provisional,
    },
    EntryPoint {
        name: "explain",
        kind: Query,
        reads: &[],
        status: Decided,
    },
    EntryPoint {
        name: "fill_template",
        kind: Query,
        reads: &[],
        status: Provisional,
    },
    EntryPoint {
        name: "infer",
        kind: Query,
        reads: &[],
        status: Decided,
    },
];
