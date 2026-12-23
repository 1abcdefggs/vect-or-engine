// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! Thin N-API shell. No logic here: every method forwards to vect_engine_core::Engine.
//! Names equal core::entrypoints::ENTRYPOINTS. openPackage, spaces, loadVectors, checkGround, addSpace,
//! searchSpace, mixRows and rowVectors are promises (index.d.ts); the other methods are still synchronous.
//! Typed DTOs are used only for decided shapes; provisional ones (L7/L9/L10) pass serde_json::Value.
use napi::bindgen_prelude::{AsyncTask, Float32Array, ToNapiValue, Uint32Array};
use napi::{
    Env, Error, JsObject, JsTypedArray, JsUnknown, NapiValue, Result, Status, Task, TypedArrayType,
};
use napi_derive::napi;
use serde_json::{json, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use vect_engine_core::mix::Mix;
use vect_engine_core::provenance::GroundCheck;
use vect_engine_core::vectors::{Fingerprint, Query, SearchOpts, SpaceInfo, VectorSpace};
use vect_engine_core::{Engine, EngineError, Folder, OpenOrder, Opened};

fn err(e: EngineError) -> Error {
    Error::new(Status::GenericFailure, e.to_string())
}

/// WHY: `as u32` would wrap a count above u32::MAX into a small wrong number; fail loudly instead.
fn count(n: usize) -> Result<u32> {
    u32::try_from(n).map_err(|_| Error::from_reason(format!("count {n} does not fit in u32")))
}

// WHY a poisoned lock is still used: the engine replaces a part only after it is fully built, so a panic
// leaves no half-written state behind.
fn read(engine: &RwLock<Engine>) -> RwLockReadGuard<'_, Engine> {
    engine.read().unwrap_or_else(PoisonError::into_inner)
}
fn write(engine: &RwLock<Engine>) -> RwLockWriteGuard<'_, Engine> {
    engine.write().unwrap_or_else(PoisonError::into_inner)
}

/// What a rejected promise carries: `err.code` and `err.message`.
pub struct Failure {
    code: &'static str,
    message: String,
}

impl From<EngineError> for Failure {
    fn from(e: EngineError) -> Self {
        Failure {
            code: e.code(),
            message: e.to_string(),
        }
    }
}

fn invalid_arg(e: impl ToString) -> Failure {
    Failure {
        code: "InvalidArg",
        message: e.to_string(),
    }
}

/// The path rule of the root crate's N-API (`verify_safe_path` in src/napi_bindings.rs), copied, not linked.
fn safe_dir(dir: String) -> std::result::Result<PathBuf, Failure> {
    let bad = |m: &str| Failure {
        code: "InvalidPath",
        message: m.to_string(),
    };
    if dir.trim().is_empty() {
        return Err(bad("Path cannot be empty"));
    }
    if dir.contains('\0') {
        return Err(bad("Path cannot contain null bytes"));
    }
    Ok(PathBuf::from(dir))
}

/// A JS number used as a count. A value beyond usize saturates, which means "all".
fn whole_number(name: &str, n: f64) -> std::result::Result<usize, Failure> {
    if n.is_finite() && n >= 0.0 && n.fract() == 0.0 {
        Ok(n as usize)
    } else {
        Err(invalid_arg(format!(
            "{name} must be a whole number of 0 or more, not {n}"
        )))
    }
}

fn to_value<T: serde::Serialize>(v: T) -> std::result::Result<Value, Failure> {
    serde_json::to_value(v).map_err(|e| Failure {
        code: "Serialize",
        message: e.to_string(),
    })
}

type Outcome = std::result::Result<Value, Failure>;

/// One call on a worker thread.
pub struct Job {
    run: Option<Box<dyn FnOnce() -> Outcome + Send>>,
}

fn job(run: impl FnOnce() -> Outcome + Send + 'static) -> AsyncTask<Job> {
    AsyncTask::new(Job {
        run: Some(Box::new(run)),
    })
}

#[napi]
impl Task for Job {
    type Output = Outcome;
    type JsValue = JsUnknown;

    fn compute(&mut self) -> Result<Outcome> {
        let run = self
            .run
            .take()
            .ok_or_else(|| Error::from_reason("job ran twice"))?;
        Ok(guarded(run))
    }

    fn resolve(&mut self, env: Env, output: Outcome) -> Result<JsUnknown> {
        match output {
            // WHY not env.to_js_value: it gives a BigInt above u32::MAX, unlike the synchronous methods.
            // SAFETY: the value is created in `env` and handed back to it.
            Ok(v) => unsafe {
                let raw = ToNapiValue::to_napi_value(env.raw(), v)?;
                JsUnknown::from_raw(env.raw(), raw)
            },
            Err(f) => Err(rejection(env, f)?),
        }
    }
}

// WHY: a panic must reject the promise, not end the app.
fn guarded<T>(
    run: impl FnOnce() -> std::result::Result<T, Failure>,
) -> std::result::Result<T, Failure> {
    catch_unwind(AssertUnwindSafe(run)).unwrap_or_else(|p| {
        let message = p
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| p.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic in the engine".into());
        Err(Failure {
            code: "Panic",
            message,
        })
    })
}

// WHY build the JS error here: napi::Error has no field for a code of our own.
fn rejection(env: Env, f: Failure) -> Result<Error> {
    let mut e = env.create_error(Error::from_reason(f.message))?;
    e.set_named_property("code", env.create_string(f.code)?)?;
    Ok(Error::from(e.into_unknown()))
}

// WHY: a synchronous method can carry `err.code` only by throwing a JS error built here.
fn thrown(env: Env, e: EngineError) -> Error {
    rejection(env, e.into()).unwrap_or_else(|e| e)
}

/// A copy of `row` in an ArrayBuffer of the JS engine. WHY not Float32Array::new: where external buffers are
/// refused (Electron), napi 2 copies and then never frees the Rust vector.
fn float32_array(env: Env, row: &[f32]) -> Result<JsTypedArray> {
    let mut buffer = env.create_arraybuffer(std::mem::size_of_val(row))?;
    // WHY native order: a typed array reads the bytes in the order of the machine.
    for (to, x) in buffer.as_chunks_mut::<4>().0.iter_mut().zip(row) {
        *to = x.to_ne_bytes();
    }
    buffer
        .into_raw()
        .into_typedarray(TypedArrayType::Float32, row.len(), 0)
}

type Rows = std::result::Result<Vec<Option<Vec<f32>>>, Failure>;

/// rowVectors on a worker thread. WHY a second task type: `Job` answers with JSON values, which have no typed
/// arrays.
pub struct RowsJob {
    engine: Arc<RwLock<Engine>>,
    space_id: String,
    refs: Vec<String>,
}

#[napi]
impl Task for RowsJob {
    type Output = Rows;
    /// An array of Float32Array or null.
    type JsValue = JsObject;

    fn compute(&mut self) -> Result<Rows> {
        Ok(guarded(|| {
            Ok(read(&self.engine).row_vectors(&self.space_id, &self.refs)?)
        }))
    }

    fn resolve(&mut self, env: Env, output: Rows) -> Result<Self::JsValue> {
        match output {
            Ok(rows) => {
                let mut out = env.create_array_with_length(rows.len())?;
                for (i, row) in rows.into_iter().enumerate() {
                    let i = count(i)?;
                    match row {
                        Some(row) => out.set_element(i, float32_array(env, &row)?)?,
                        None => out.set_element(i, env.get_null()?)?,
                    }
                }
                Ok(out)
            }
            Err(f) => Err(rejection(env, f)?),
        }
    }
}

#[napi(object)]
pub struct JsMix {
    pub start: Uint32Array,
    pub to: Uint32Array,
    pub weight: Float32Array,
}

#[napi(object)]
pub struct JsQuery {
    pub fingerprint: Value,
    pub vectors: Vec<Float32Array>,
}

#[napi(object)]
pub struct JsSearchOpts {
    // WHY f64: u32 would wrap -1 to 4294967295 and return every row.
    pub top_k: f64,
    pub refs: Option<Vec<String>>,
}

#[napi(js_name = "Engine")]
pub struct JsEngine {
    inner: Arc<RwLock<Engine>>,
    opens: OpenOrder,
}

// WHY: clippy asks for Default beside a public new(); JS only sees the constructor.
impl Default for JsEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[napi]
impl JsEngine {
    #[napi(constructor)]
    pub fn new() -> Self {
        let engine = Engine::new();
        Self {
            opens: engine.open_order(),
            inner: Arc::new(RwLock::new(engine)),
        }
    }

    #[napi]
    pub fn open_package(&self, dir: String) -> AsyncTask<Job> {
        let engine = self.inner.clone();
        // WHY numbered here, on the JS thread: the order of the calls decides which of overlapping opens wins.
        let ticket = self.opens.next_ticket();
        job(move || {
            // WHY read before the lock: searches go on while the files are read.
            let opened = Opened::from_dir(&safe_dir(dir)?)?;
            to_value(write(&engine).store_package(ticket, opened)?)
        })
    }
    #[napi]
    pub fn spaces(&self, dir: String) -> AsyncTask<Job> {
        let engine = self.inner.clone();
        job(move || {
            let dir = safe_dir(dir)?;
            // WHY the lock is dropped before the read: a waiting writer would hold up every search meanwhile.
            // WHY resolved first: the disk is not read under the lock.
            let folder = Folder::new(&dir);
            read(&engine).check_folder(&folder)?;
            to_value(VectorSpace::list(&dir)?)
        })
    }
    #[napi]
    pub fn load_vectors(&self, dir: String, space_id: String) -> AsyncTask<Job> {
        let engine = self.inner.clone();
        job(move || {
            let dir = safe_dir(dir)?;
            // WHY three steps: the file is read and checked without a lock, so searches go on meanwhile.
            // WHY resolved first: the disk is not read under the lock.
            let folder = Folder::new(&dir);
            let ticket = read(&engine).vector_ticket(&folder)?;
            let space = VectorSpace::from_dir(&dir, &space_id)?;
            to_value(write(&engine).insert_space(ticket, space)?)
        })
    }
    #[napi]
    pub fn check_ground(&self, dir: String) -> AsyncTask<Job> {
        let engine = self.inner.clone();
        job(move || {
            let dir = safe_dir(dir)?;
            // WHY the lock is dropped before the read: the file is large, and loads must not wait for it.
            // WHY resolved first: the disk is not read under the lock.
            let folder = Folder::new(&dir);
            read(&engine).check_folder(&folder)?;
            to_value(GroundCheck::from_dir(&dir)?)
        })
    }
    // WHY catch_unwind: napi 2 panics on a BigInt inside `space` while it reads the arguments.
    #[napi(catch_unwind)]
    pub fn add_space(&self, space: Value, refs: Vec<String>, data: Float32Array) -> AsyncTask<Job> {
        let engine = self.inner.clone();
        // WHY copy now: a typed array belongs to the JS thread.
        let data = data.to_vec();
        job(move || {
            let space: SpaceInfo = serde_json::from_value(space).map_err(invalid_arg)?;
            let ticket = read(&engine).load_ticket();
            // WHY built before the write lock: checking every row takes long.
            let space = VectorSpace::new(space, refs, data)?;
            to_value(write(&engine).insert_space(ticket, space)?)
        })
    }
    // WHY catch_unwind: the same for a BigInt inside `query.fingerprint`.
    #[napi(catch_unwind)]
    pub fn search_space(
        &self,
        space_id: String,
        query: JsQuery,
        opts: JsSearchOpts,
    ) -> AsyncTask<Job> {
        let engine = self.inner.clone();
        let vectors: Vec<Vec<f32>> = query.vectors.iter().map(|v| v.to_vec()).collect();
        let (fingerprint, top_k, refs) =
            (query.fingerprint, opts.top_k, opts.refs.unwrap_or_default());
        job(move || {
            let fingerprint: Fingerprint =
                serde_json::from_value(fingerprint).map_err(invalid_arg)?;
            let top_k = whole_number("topK", top_k)?;
            let found = read(&engine).search_space(
                &space_id,
                &Query {
                    fingerprint: &fingerprint,
                    vectors: &vectors,
                },
                &SearchOpts { top_k, refs: &refs },
            )?;
            Ok(json!(found))
        })
    }

    #[napi]
    pub fn mix_rows(&self, space_id: String, refs: Vec<String>, mix: JsMix) -> AsyncTask<Job> {
        let engine = self.inner.clone();
        // WHY copy now: typed arrays belong to the JS thread.
        let (start, to, weight) = (mix.start.to_vec(), mix.to.to_vec(), mix.weight.to_vec());
        job(move || {
            // WHY three steps: the sums are made without a lock, so searches go on meanwhile.
            let (ticket, base) = read(&engine).space(&space_id)?;
            let mix = Mix {
                start: &start,
                to: &to,
                weight: &weight,
            };
            let (next, replaced) = base.mixed(&refs, mix)?;
            write(&engine).replace_space(ticket, &base, next)?;
            to_value(replaced)
        })
    }
    #[napi]
    pub fn row_vectors(&self, space_id: String, refs: Vec<String>) -> AsyncTask<RowsJob> {
        AsyncTask::new(RowsJob {
            engine: self.inner.clone(),
            space_id,
            refs,
        })
    }

    #[napi]
    pub fn load_lexicon(&mut self, dir: String) -> Result<Value> {
        let r = write(&self.inner)
            .load_lexicon(Path::new(&dir))
            .map_err(err)?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    #[napi]
    pub fn load_mappings(&mut self, dir: String) -> Result<u32> {
        write(&self.inner)
            .load_mappings(Path::new(&dir))
            .map_err(err)
            .and_then(count)
    }
    #[napi]
    pub fn load_graph(&mut self, env: Env, dir: String) -> Result<Value> {
        let r = write(&self.inner)
            .load_graph(Path::new(&dir))
            .map_err(|e| thrown(env, e))?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    #[napi]
    pub fn load_registry(&mut self, dir: String) -> Result<String> {
        write(&self.inner)
            .load_registry(Path::new(&dir))
            .map_err(err)
    }
    #[napi]
    pub fn load_ground(&mut self, env: Env, dir: String) -> Result<Value> {
        let r = write(&self.inner)
            .load_ground(Path::new(&dir))
            .map_err(|e| thrown(env, e))?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    // PROVISIONAL loaders: format of L7 / L9 / L10 undecided.
    #[napi]
    pub fn load_rules(&mut self, dir: String) -> Result<u32> {
        write(&self.inner)
            .load_rules(Path::new(&dir))
            .map_err(err)
            .and_then(count)
    }
    #[napi]
    pub fn load_intent(&mut self, dir: String) -> Result<()> {
        write(&self.inner).load_intent(Path::new(&dir)).map_err(err)
    }
    #[napi]
    pub fn load_templates(&mut self, dir: String) -> Result<u32> {
        write(&self.inner)
            .load_templates(Path::new(&dir))
            .map_err(err)
            .and_then(count)
    }

    #[napi]
    pub fn kb_info(&self) -> Result<Value> {
        let r = read(&self.inner).kb_info().map_err(err)?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    #[napi]
    pub fn lookup(&self, term: String) -> Result<Value> {
        let r = read(&self.inner).lookup(&term).map_err(err)?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    #[napi]
    pub fn analyze(&self, text: String) -> Result<Value> {
        let r = read(&self.inner).analyze(&text).map_err(err)?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    #[napi]
    pub fn infer(&self, text: String) -> Result<Value> {
        let r = read(&self.inner).infer(&text).map_err(err)?;
        serde_json::to_value(r).map_err(|e| Error::from_reason(e.to_string()))
    }
    // TODO: set_settings, build_index, prefix, resolve, members_of, mappings, related, check_rules, rank,
    // explain, fill_template. Same one-line forwarding pattern.
}
