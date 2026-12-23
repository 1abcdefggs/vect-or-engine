// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! The public surface (Deep Module). Entry point names equal N-API names and entrypoints.rs names; the load
//! tickets and `insert_space` are only for a host that shares the engine behind a lock.
use crate::concepts::{ConceptIndex, Resolution};
use crate::error::{EngineError, Result};
use crate::graph::{EdgeRow, Graph, GraphLoad, Path, TraverseOpts};
use crate::ids::roles::{GRAPH, GROUND};
use crate::ids::{CommonId, NodeRef};
use crate::lexicon::{Analysis, Lexicon, Reading};
use crate::mix::Mix;
use crate::package::{DirSource, FileSource, PackageInfo};
use crate::pipeline::{InferContext, Pipeline, Ranked};
use crate::provenance::{Ground, GroundCheck, GroundLoad, Provenance};
use crate::settings::RuntimeSettings;
use crate::vectors::{Query, SearchOpts, SpaceHits, SpaceInfo, VectorSpace};
use std::collections::BTreeMap;
use std::path::{Path as FsPath, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Taken before a space is built outside the engine; see `Engine::insert_space`.
#[derive(Clone, Copy, Debug)]
pub struct LoadTicket(u64);

/// Numbers the open_package calls in the order they were made. WHY apart from the engine: a host takes the number
/// without waiting for the engine lock.
#[derive(Clone, Default)]
pub struct OpenOrder(Arc<AtomicU64>);

impl OpenOrder {
    pub fn next_ticket(&self) -> OpenTicket {
        OpenTicket(self.0.fetch_add(1, Ordering::Relaxed) + 1)
    }
}

/// The place of one open_package call in that order; see `Engine::store_package`.
#[derive(Clone, Copy, Debug)]
pub struct OpenTicket(u64);

/// A package read from its folder, not stored yet.
pub struct Opened {
    info: PackageInfo,
    folder: PathBuf,
}

impl Opened {
    /// Reads manifest.json. WHY apart from the engine: a shared engine reads files without its lock.
    pub fn from_dir(dir: &FsPath) -> Result<Self> {
        let info = crate::package::open_package(dir)?;
        Ok(Self {
            info,
            folder: Folder::new(dir).resolved.map_err(EngineError::Io)?,
        })
    }
}

/// A folder resolved for comparison with the opened one. WHY apart from the engine: resolving reads the disk, which
/// a shared engine must not do under its lock.
pub struct Folder {
    given: PathBuf,
    /// The text of the Io error when it cannot be resolved. WHY kept: PackageNotOpened is reported before it.
    resolved: std::result::Result<PathBuf, String>,
}

impl Folder {
    pub fn new(dir: &FsPath) -> Self {
        Self {
            given: dir.to_path_buf(),
            resolved: std::fs::canonicalize(dir).map_err(|e| e.to_string()),
        }
    }
}

#[derive(Default)]
pub struct Engine {
    package: Option<PackageInfo>,
    /// The resolved folder of `package`.
    folder: PathBuf,
    opens: OpenOrder,
    /// Ticket of the stored package.
    stored: u64,
    /// Counts the successful open_package calls. WHY a counter, not the folder: reopening the same folder
    /// after Studio replaced it must also refuse a load that began before.
    generation: u64,
    lexicon: Lexicon,
    /// WHY Arc: `mix_rows` of a shared engine works on a space while searches go on.
    spaces: BTreeMap<String, Arc<VectorSpace>>,
    concepts: ConceptIndex,
    graph: Graph,
    ground: Ground,
    settings: RuntimeSettings,
    pipeline: Option<Pipeline>,
}

macro_rules! stub {
    ($n:literal) => {
        Err(EngineError::Unimplemented($n))
    };
}

impl Engine {
    pub fn new() -> Self {
        Self {
            pipeline: Some(Pipeline::builtin()),
            ..Default::default()
        }
    }
    fn opened(&self) -> Result<&PackageInfo> {
        self.package.as_ref().ok_or(EngineError::PackageNotOpened)
    }

    // ---- loaders (all require open_package first) ----
    /// Reads manifest.json first. Success is what allows every other loader. Opening a package drops
    /// everything loaded from the previous one; the runtime settings are kept.
    /// A caller that shares the engine behind a lock uses `open_order`, `Opened::from_dir` and `store_package`
    /// instead.
    pub fn open_package(&mut self, dir: &FsPath) -> Result<PackageInfo> {
        let ticket = self.opens.next_ticket();
        self.store_package(ticket, Opened::from_dir(dir)?)
    }
    pub fn open_order(&self) -> OpenOrder {
        self.opens.clone()
    }
    /// Stores a read package. Of overlapping opens the one asked for last wins, however long each read takes:
    /// an earlier one that arrives after it is refused with PackageChanged and changes nothing. A failed open
    /// stores nothing, so it does not refuse the others.
    pub fn store_package(&mut self, ticket: OpenTicket, opened: Opened) -> Result<PackageInfo> {
        if ticket.0 < self.stored {
            return Err(EngineError::PackageChanged);
        }
        let settings = std::mem::take(&mut self.settings);
        let opens = self.opens.clone();
        let generation = self.generation + 1;
        *self = Engine::new();
        self.generation = generation;
        self.opens = opens;
        self.stored = ticket.0;
        self.settings = settings;
        self.folder = opened.folder;
        self.package = Some(opened.info.clone());
        Ok(opened.info)
    }
    /// Refuses a folder other than the opened one. WHY: its files would be mixed with this package.
    pub fn check_folder(&self, folder: &Folder) -> Result<()> {
        self.opened()?;
        match &folder.resolved {
            Ok(resolved) if *resolved == self.folder => Ok(()),
            Ok(_) => Err(EngineError::FolderMismatch(
                folder.given.display().to_string(),
            )),
            Err(e) => Err(EngineError::Io(e.clone())),
        }
    }
    pub fn load_lexicon(&mut self, _dir: &FsPath) -> Result<Vec<crate::lexicon::LexiconStats>> {
        self.opened()?;
        stub!("load_lexicon")
    }
    /// The vector files directly in `dir`, sorted by file name. Nothing is loaded.
    pub fn spaces(&self, dir: &FsPath) -> Result<Vec<SpaceInfo>> {
        self.check_folder(&Folder::new(dir))?;
        VectorSpace::list(dir)
    }
    /// Loads one space and returns its row count. Loading a space again replaces it; a failed load keeps the old one.
    /// A caller that shares the engine behind a lock uses `vector_ticket`, `VectorSpace::from_dir` and
    /// `insert_space` instead, so that searches do not wait for the file to be read.
    pub fn load_vectors(&mut self, dir: &FsPath, space_id: &str) -> Result<usize> {
        let ticket = self.vector_ticket(&Folder::new(dir))?;
        self.insert_space(ticket, VectorSpace::from_dir(dir, space_id)?)
    }
    /// The ticket for a space read from `folder`. Fails until that folder is the open package.
    pub fn vector_ticket(&self, folder: &Folder) -> Result<LoadTicket> {
        self.check_folder(folder)?;
        Ok(self.load_ticket())
    }
    /// The ticket for a space built from memory, which needs no package.
    pub fn load_ticket(&self) -> LoadTicket {
        LoadTicket(self.generation)
    }
    /// Puts a built space in, replacing one of the same id. Refused when a package was opened after the ticket.
    pub fn insert_space(&mut self, ticket: LoadTicket, space: VectorSpace) -> Result<usize> {
        if ticket.0 != self.generation {
            return Err(EngineError::PackageChanged);
        }
        let rows = space.rows();
        self.spaces.insert(space.id().to_string(), Arc::new(space));
        Ok(rows)
    }
    /// The same space built from memory, for dictionaries without vector files (v2 JSON). WHY no open_package:
    /// such a dictionary has no manifest, and the Editor must not need a second engine for it.
    pub fn add_space(
        &mut self,
        space: SpaceInfo,
        refs: Vec<String>,
        data: Vec<f32>,
    ) -> Result<usize> {
        let ticket = self.load_ticket();
        self.insert_space(ticket, VectorSpace::new(space, refs, data)?)
    }
    /// Replaces rows by weighted sums of rows (see `VectorSpace::mixed`) and returns how many. A refused call
    /// changes nothing. A caller that shares the engine behind a lock uses `space`, `VectorSpace::mixed` and
    /// `replace_space` instead, so that searches go on while the sums are made.
    pub fn mix_rows(&mut self, space_id: &str, refs: &[String], mix: Mix) -> Result<usize> {
        let (ticket, base) = self.space(space_id)?;
        let (next, replaced) = base.mixed(refs, mix)?;
        self.replace_space(ticket, &base, next)?;
        Ok(replaced)
    }
    /// A loaded space, with the ticket to replace it.
    pub fn space(&self, space_id: &str) -> Result<(LoadTicket, Arc<VectorSpace>)> {
        let space = self
            .spaces
            .get(space_id)
            .ok_or_else(|| EngineError::SpaceNotFound(space_id.into()))?;
        Ok((self.load_ticket(), space.clone()))
    }
    /// Puts `next` where `base` is. Refused when a package was opened or the space replaced since `space`.
    pub fn replace_space(
        &mut self,
        ticket: LoadTicket,
        base: &Arc<VectorSpace>,
        next: VectorSpace,
    ) -> Result<()> {
        let current = self.spaces.get(base.id());
        if ticket.0 != self.generation || !current.is_some_and(|c| Arc::ptr_eq(c, base)) {
            return Err(EngineError::PackageChanged);
        }
        self.insert_space(ticket, next).map(|_| ())
    }
    /// The unit vectors of single rows; None for an unknown ref.
    pub fn row_vectors(&self, space_id: &str, refs: &[String]) -> Result<Vec<Option<Vec<f32>>>> {
        Ok(self.space(space_id)?.1.row_vectors(refs))
    }
    pub fn load_rules(&mut self, _dir: &FsPath) -> Result<usize> {
        self.opened()?;
        Err(EngineError::Provisional("load_rules"))
    }
    pub fn load_intent(&mut self, _dir: &FsPath) -> Result<()> {
        self.opened()?;
        Err(EngineError::Provisional("load_intent"))
    }
    pub fn load_templates(&mut self, _dir: &FsPath) -> Result<usize> {
        self.opened()?;
        Err(EngineError::Provisional("load_templates"))
    }
    pub fn load_mappings(&mut self, _dir: &FsPath) -> Result<usize> {
        self.opened()?;
        stub!("load_mappings")
    }
    /// Reads graph.json (rows share `EdgeRow` with map.json). A missing file is an error: only ground is optional.
    pub fn load_graph(&mut self, dir: &FsPath) -> Result<GraphLoad> {
        self.check_folder(&Folder::new(dir))?;
        let src = DirSource {
            root: dir.to_path_buf(),
        };
        let bytes = src.read(&GRAPH, GRAPH.as_str())?;
        self.graph.load(GRAPH.as_str(), &bytes)
    }
    pub fn load_registry(&mut self, _dir: &FsPath) -> Result<String> {
        self.opened()?;
        stub!("load_registry")
    }
    /// Lazy. `available` is false when ground.jsonl is absent (a shared export has none, L0-1).
    pub fn load_ground(&mut self, dir: &FsPath) -> Result<GroundLoad> {
        self.check_folder(&Folder::new(dir))?;
        let path = DirSource {
            root: dir.to_path_buf(),
        }
        .resolve(GROUND.as_str())?;
        self.ground.load(&path)
    }
    /// Reads ground.jsonl and names its unknown fields; nothing is loaded. A caller that shares the engine behind a
    /// lock uses `GroundCheck::from_dir` instead, so that others do not wait for the file to be read.
    pub fn check_ground(&self, dir: &FsPath) -> Result<GroundCheck> {
        self.check_folder(&Folder::new(dir))?;
        GroundCheck::from_dir(dir)
    }
    pub fn ground_line(&self, i: usize) -> Result<crate::provenance::GroundLine> {
        self.ground.line(i)
    }
    pub fn graph_edges(&self) -> &[EdgeRow] {
        self.graph.edges()
    }

    // ---- settings / info ----
    pub fn set_settings(&mut self, s: RuntimeSettings) {
        self.settings = s;
    }
    pub fn kb_info(&self) -> Result<PackageInfo> {
        self.opened().cloned()
    }
    pub fn build_index(&mut self, space_id: &str) -> Result<usize> {
        let space = self
            .spaces
            .get_mut(space_id)
            .ok_or_else(|| EngineError::SpaceNotFound(space_id.into()))?;
        Arc::make_mut(space).build_index()
    }

    // ---- L1 ----
    pub fn lookup(&self, term: &str) -> Result<Vec<Reading>> {
        self.lexicon.lookup(term)
    }
    pub fn prefix(&self, term: &str, limit: usize) -> Result<Vec<Reading>> {
        self.lexicon.prefix(term, limit)
    }

    // ---- stages ----
    pub fn analyze(&self, text: &str) -> Result<Analysis> {
        self.lexicon.analyze(text)
    } // stage 0, 0b
    pub fn search_space(
        &self,
        space_id: &str,
        q: &Query,
        o: &SearchOpts,
    ) -> Result<Vec<SpaceHits>> {
        // stage 1
        self.spaces
            .get(space_id)
            .ok_or_else(|| EngineError::SpaceNotFound(space_id.into()))?
            .search(q, o)
    }
    pub fn resolve(&self, n: &NodeRef) -> Result<Resolution> {
        self.concepts.resolve(n)
    } // stage 2
    pub fn members_of(&self, c: &CommonId) -> Result<Vec<NodeRef>> {
        self.concepts.members_of(c)
    }
    pub fn mappings(&self, n: &NodeRef) -> Result<Vec<EdgeRow>> {
        self.concepts.mappings(n)
    }
    pub fn related(&self, n: &NodeRef, o: &TraverseOpts) -> Result<Vec<Path>> {
        self.graph.related(n, o, &self.concepts)
    } // stage 3
    pub fn check_rules(
        &self,
        _target: &crate::rules::RuleTarget,
    ) -> Result<crate::rules::RuleOutcome> {
        Err(EngineError::Provisional("check_rules"))
    } // stage 4
    pub fn rank(&self, _c: Vec<Ranked>) -> Result<Vec<Ranked>> {
        Err(EngineError::Provisional("rank"))
    } // stage 5
    pub fn explain(&self, ids: &[String]) -> Result<Vec<Provenance>> {
        self.ground.provenance(ids)
    } // stage 6
    pub fn fill_template(&self, _name: &str, _r: &[Ranked]) -> Result<serde_json::Value> {
        Err(EngineError::Provisional("fill_template"))
    } // stage 7

    /// Module 0 path: runs the whole built-in flow.
    pub fn infer(&self, text: &str) -> Result<Vec<Ranked>> {
        let mut cx = InferContext {
            text: text.into(),
            ..Default::default()
        };
        self.pipeline
            .as_ref()
            .ok_or(EngineError::Unimplemented("infer"))?
            .run(&mut cx)?;
        Ok(cx.ranked)
    }
}
