// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! vect-engine-core: pure-Rust core of the 10LAYER v4 engine (no N-API here).
//!
//! Design notes:
//! - Deep Module: `Engine` is the surface; everything else is `pub(crate)`-shaped detail. One exception:
//!   `VectorSpace::from_dir` / `new` build a space without the engine, for `Engine::insert_space`. `VectorSpace::list`,
//!   `GroundCheck::from_dir` and `Opened::from_dir` read package files without it.
//! - Open registries: layers, file roles and stages are string ids, never fixed 0..9 enums.
//! - Module 0: `Engine::infer` runs the built-in stages directly; interceptors are optional.
//! - PROVISIONAL: `rules` (L7), `template` (L9), `intent` (L10) shapes are placeholders until decided.

pub mod concepts;
pub mod entrypoints;
pub mod error;
pub mod graph;
pub mod ids;
pub mod intent; // PROVISIONAL (L10)
pub mod lexicon;
pub mod mix;
pub mod package;
pub mod pipeline;
pub mod provenance;
pub mod rules; // PROVISIONAL (L7)
pub mod settings;
pub mod template; // PROVISIONAL (L9)
mod unknown;
mod vec_file;
pub mod vectors;

mod engine;
pub use engine::{Engine, Folder, LoadTicket, OpenOrder, OpenTicket, Opened};
pub use error::{EngineError, Result};
