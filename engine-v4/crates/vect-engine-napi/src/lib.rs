// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! Thin N-API shell. No logic here: every method forwards to vect_engine_core::Engine.
//! Names equal core::entrypoints::ENTRYPOINTS. Loaders should become AsyncTask (do not block Electron main).
//! Typed DTOs are used only for decided shapes; provisional ones (L7/L9/L10) pass serde_json::Value.
use napi::{Error, Result, Status};
use napi_derive::napi;
use std::path::Path;
use vect_engine_core::{Engine, EngineError};

fn err(e: EngineError) -> Error {
    Error::new(Status::GenericFailure, e.to_string())
}

#[napi(js_name = "Engine")]
pub struct JsEngine {
    inner: Engine,
}

#[napi]
impl JsEngine {
    #[napi(constructor)]
    pub fn new() -> Self { Self { inner: Engine::new() } }

    #[napi]
    pub fn open_package(&mut self, dir: String) -> Result<serde_json::Value> {
        let r = self.inner.open_package(Path::new(&dir)).map_err(err)?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    #[napi]
    pub fn load_lexicon(&mut self, dir: String) -> Result<serde_json::Value> {
        let r = self.inner.load_lexicon(Path::new(&dir)).map_err(err)?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    #[napi]
    pub fn load_vectors(&mut self, dir: String) -> Result<u32> {
        self.inner.load_vectors(Path::new(&dir)).map(|n| n as u32).map_err(err)
    }
    #[napi]
    pub fn load_mappings(&mut self, dir: String) -> Result<u32> {
        self.inner.load_mappings(Path::new(&dir)).map(|n| n as u32).map_err(err)
    }
    #[napi]
    pub fn load_graph(&mut self, dir: String) -> Result<u32> {
        self.inner.load_graph(Path::new(&dir)).map(|n| n as u32).map_err(err)
    }
    #[napi]
    pub fn load_registry(&mut self, dir: String) -> Result<String> {
        self.inner.load_registry(Path::new(&dir)).map_err(err)
    }
    #[napi]
    pub fn load_ground(&mut self, dir: String) -> Result<bool> {
        self.inner.load_ground(Path::new(&dir)).map_err(err)
    }
    // PROVISIONAL loaders: format of L7 / L9 / L10 undecided.
    #[napi]
    pub fn load_rules(&mut self, dir: String) -> Result<u32> {
        self.inner.load_rules(Path::new(&dir)).map(|n| n as u32).map_err(err)
    }
    #[napi]
    pub fn load_intent(&mut self, dir: String) -> Result<()> {
        self.inner.load_intent(Path::new(&dir)).map_err(err)
    }
    #[napi]
    pub fn load_templates(&mut self, dir: String) -> Result<u32> {
        self.inner.load_templates(Path::new(&dir)).map(|n| n as u32).map_err(err)
    }

    #[napi]
    pub fn kb_info(&self) -> Result<serde_json::Value> {
        let r = self.inner.kb_info().map_err(err)?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    #[napi]
    pub fn lookup(&self, term: String) -> Result<serde_json::Value> {
        let r = self.inner.lookup(&term).map_err(err)?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    #[napi]
    pub fn analyze(&self, text: String) -> Result<serde_json::Value> {
        let r = self.inner.analyze(&text).map_err(err)?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    #[napi]
    pub fn infer(&self, text: String) -> Result<serde_json::Value> {
        let r = self.inner.infer(&text).map_err(err)?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    // TODO: set_settings, build_index, prefix, search_space (Float32Array = zero-copy), resolve, members_of,
    // mappings, related, check_rules, rank, explain, fill_template. Same one-line forwarding pattern.
}
