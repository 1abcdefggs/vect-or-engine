// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! The only public surface (Deep Module). Method names equal N-API names and entrypoints.rs names.
use crate::concepts::{ConceptIndex, Resolution};
use crate::error::{EngineError, Result};
use crate::graph::{EdgeRow, Graph, Path, TraverseOpts};
use crate::ids::{CommonId, NodeRef};
use crate::lexicon::{Analysis, Lexicon, Reading};
use crate::ids::roles::{GRAPH, GROUND};
use crate::package::{DirSource, FileSource, PackageInfo};
use crate::pipeline::{InferContext, Pipeline, Ranked};
use crate::provenance::{Ground, Provenance};
use crate::settings::RuntimeSettings;
use crate::vectors::{Candidate, QueryVector, VectorSpace};
use std::collections::BTreeMap;
use std::path::Path as FsPath;

#[derive(Default)]
pub struct Engine {
    package: Option<PackageInfo>,
    lexicon: Lexicon,
    spaces: BTreeMap<String, VectorSpace>,
    concepts: ConceptIndex,
    graph: Graph,
    ground: Ground,
    settings: RuntimeSettings,
    pipeline: Option<Pipeline>,
}

macro_rules! stub { ($n:literal) => { Err(EngineError::Unimplemented($n)) }; }

impl Engine {
    pub fn new() -> Self { Self { pipeline: Some(Pipeline::builtin()), ..Default::default() } }
    fn opened(&self) -> Result<&PackageInfo> { self.package.as_ref().ok_or(EngineError::PackageNotOpened) }

    // ---- loaders (all require open_package first) ----
    /// Reads manifest.json first. Success is what allows every other loader. Opening a package drops
    /// everything loaded from the previous one; the runtime settings are kept.
    pub fn open_package(&mut self, dir: &FsPath) -> Result<PackageInfo> {
        let info = crate::package::open_package(dir)?;
        let settings = std::mem::take(&mut self.settings);
        *self = Engine::new();
        self.settings = settings;
        self.package = Some(info.clone());
        Ok(info)
    }
    pub fn load_lexicon(&mut self, _dir: &FsPath) -> Result<Vec<crate::lexicon::LexiconStats>> { self.opened()?; stub!("load_lexicon") }
    pub fn load_vectors(&mut self, _dir: &FsPath) -> Result<usize> { self.opened()?; stub!("load_vectors") }
    pub fn load_rules(&mut self, _dir: &FsPath) -> Result<usize> { self.opened()?; Err(EngineError::Provisional("load_rules")) }
    pub fn load_intent(&mut self, _dir: &FsPath) -> Result<()> { self.opened()?; Err(EngineError::Provisional("load_intent")) }
    pub fn load_templates(&mut self, _dir: &FsPath) -> Result<usize> { self.opened()?; Err(EngineError::Provisional("load_templates")) }
    pub fn load_mappings(&mut self, _dir: &FsPath) -> Result<usize> { self.opened()?; stub!("load_mappings") }
    /// Reads graph.json (rows share `EdgeRow` with map.json). A missing file is an error: only ground is optional.
    pub fn load_graph(&mut self, dir: &FsPath) -> Result<usize> {
        self.opened()?;
        let src = DirSource { root: dir.to_path_buf() };
        let bytes = src.read(&GRAPH, GRAPH.as_str())?;
        self.graph.load(GRAPH.as_str(), &bytes)
    }
    pub fn load_registry(&mut self, _dir: &FsPath) -> Result<String> { self.opened()?; stub!("load_registry") }
    /// Lazy. `Ok(false)` when ground.jsonl is absent (a shared export has none, L0-1).
    pub fn load_ground(&mut self, dir: &FsPath) -> Result<bool> {
        self.opened()?;
        let path = DirSource { root: dir.to_path_buf() }.resolve(GROUND.as_str())?;
        self.ground.load(&path)
    }
    pub fn ground_line(&self, i: usize) -> Result<crate::provenance::GroundLine> { self.ground.line(i) }
    pub fn graph_edges(&self) -> &[EdgeRow] { self.graph.edges() }

    // ---- settings / info ----
    pub fn set_settings(&mut self, s: RuntimeSettings) { self.settings = s; }
    pub fn kb_info(&self) -> Result<PackageInfo> { self.opened().cloned() }
    pub fn build_index(&mut self, space_id: &str) -> Result<usize> {
        self.spaces.get_mut(space_id).ok_or_else(|| EngineError::SpaceNotFound(space_id.into()))?.build_index()
    }

    // ---- L1 ----
    pub fn lookup(&self, term: &str) -> Result<Vec<Reading>> { self.lexicon.lookup(term) }
    pub fn prefix(&self, term: &str, limit: usize) -> Result<Vec<Reading>> { self.lexicon.prefix(term, limit) }

    // ---- stages ----
    pub fn analyze(&self, text: &str) -> Result<Analysis> { self.lexicon.analyze(text) } // stage 0, 0b
    pub fn search_space(&self, space_id: &str, q: &QueryVector, top_k: usize) -> Result<Vec<Candidate>> { // stage 1
        self.spaces.get(space_id).ok_or_else(|| EngineError::SpaceNotFound(space_id.into()))?.search(q, top_k)
    }
    pub fn resolve(&self, n: &NodeRef) -> Result<Resolution> { self.concepts.resolve(n) } // stage 2
    pub fn members_of(&self, c: &CommonId) -> Result<Vec<NodeRef>> { self.concepts.members_of(c) }
    pub fn mappings(&self, n: &NodeRef) -> Result<Vec<EdgeRow>> { self.concepts.mappings(n) }
    pub fn related(&self, n: &NodeRef, o: &TraverseOpts) -> Result<Vec<Path>> { self.graph.related(n, o, &self.concepts) } // stage 3
    pub fn check_rules(&self, _target: &crate::rules::RuleTarget) -> Result<crate::rules::RuleOutcome> { Err(EngineError::Provisional("check_rules")) } // stage 4
    pub fn rank(&self, _c: Vec<Ranked>) -> Result<Vec<Ranked>> { Err(EngineError::Provisional("rank")) } // stage 5
    pub fn explain(&self, ids: &[String]) -> Result<Vec<Provenance>> { self.ground.provenance(ids) } // stage 6
    pub fn fill_template(&self, _name: &str, _r: &[Ranked]) -> Result<serde_json::Value> { Err(EngineError::Provisional("fill_template")) } // stage 7

    /// Module 0 path: runs the whole built-in flow.
    pub fn infer(&self, text: &str) -> Result<Vec<Ranked>> {
        let mut cx = InferContext { text: text.into(), ..Default::default() };
        self.pipeline.as_ref().ok_or(EngineError::Unimplemented("infer"))?.run(&mut cx)?;
        Ok(cx.ranked)
    }
}
