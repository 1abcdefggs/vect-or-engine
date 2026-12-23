// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! L6. One space per model: fingerprint check and exact scan over unit vectors in memory.
use crate::error::{EngineError, Result};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelRef {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hf_id: Option<String>,
    pub revision: String,
}

/// WHY strings default to empty: the prefixes are optional in vec.schema.json.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Roles {
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub passage: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TextTemplateRef {
    pub id: String,
    pub version: String,
    /// WHY an Option, not an empty string: a file without it differs from a file with it, so their rows are not merged.
    #[serde(
        rename = "cleaningRuleVersion",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub cleaning_rule_version: Option<String>,
}

/// The head of a `.vec.json`: everything except the rows. Unknown keys are accepted; `Engine::spaces` names them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInfo {
    pub space: String,
    pub model: ModelRef,
    pub dimensions: usize,
    #[serde(default)]
    pub run_dtype: String,
    pub storage_dtype: String,
    #[serde(default)]
    pub pooling: String,
    /// WHY default false: a file that does not say its rows are unit length is refused at load.
    #[serde(default)]
    pub normalize: bool,
    pub metric: String,
    #[serde(default)]
    pub roles: Roles,
    #[serde(default)]
    pub text_template: TextTemplateRef,
    /// Rows. Set from the rows that are there, not read from the file.
    #[serde(default)]
    pub count: usize,
    /// `<file name>: <path>`, filled by `Engine::spaces` only. Not read from a file or from a caller.
    #[serde(default, skip_deserializing)]
    pub unknown_fields: Vec<String>,
}

/// How a query vector was made. The host's embedder sends it with the vectors.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fingerprint {
    /// Names the exact model build. WHY no model name: builds of one model share a revision, not a name.
    pub revision: String,
    pub pooling: String,
    pub normalize: bool,
    pub metric: String,
    /// The text put before the query; compared with `roles.query` of the space.
    pub prefix: String,
    pub dim: usize,
    /// Recorded, never refuses. WHY: q8 queries rank fp32 passages as well as fp32 queries (cosine 0.996,
    /// 1,609 test cases).
    pub dtype: String,
}

impl Fingerprint {
    /// Names of the fields that refuse a search. dim is not listed: it is reported as DimensionMismatch.
    /// WHY metric is here: cosine, dot and l2 give different scales.
    pub fn diff(&self, other: &Fingerprint) -> Vec<&'static str> {
        let mut d = vec![];
        if self.revision != other.revision {
            d.push("revision");
        }
        if self.pooling != other.pooling {
            d.push("pooling");
        }
        if self.normalize != other.normalize {
            d.push("normalize");
        }
        if self.metric != other.metric {
            d.push("metric");
        }
        if self.prefix != other.prefix {
            d.push("prefix");
        }
        d
    }
}

/// 1 to 4 query vectors of one model, e.g. the selection and its sentence.
pub struct Query<'a> {
    pub fingerprint: &'a Fingerprint,
    pub vectors: &'a [Vec<f32>],
}

pub struct SearchOpts<'a> {
    /// 0 is allowed: only refs and statistics.
    pub top_k: usize,
    /// Items whose similarity is wanted whatever their rank.
    pub refs: &'a [String],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Candidate {
    #[serde(rename = "ref")]
    pub reference: String,
    /// Raw cosine similarity. Scales differ per model and query; use mean and sd to align them.
    pub sim: f32,
}

/// The answer for one query vector.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpaceHits {
    /// Highest first, ties by row order.
    pub hits: Vec<Candidate>,
    /// Same order as `SearchOpts::refs`; None for an unknown ref.
    pub refs: Vec<Option<f32>>,
    /// Over all rows of the space. WHY: ranking uses (sim - mean) / sd.
    pub mean: f32,
    /// Population standard deviation over all rows.
    pub sd: f32,
    pub count: u32,
}

const MAX_QUERIES: usize = 4;
/// WHY 0.01: float32 rounding of a unit vector is far below it, an unnormalised vector far above.
const NORM_TOLERANCE: f64 = 0.01;
/// Rows scored for all query vectors before moving on. WHY: the vectors share one pass over memory.
const BLOCK_ROWS: usize = 64;
/// Rows per parallel task. WHY fixed, not derived from the thread count: the f64 sums are added in the same
/// order on every machine, so the result does not depend on the number of threads.
const TASK_ROWS: usize = 16 * BLOCK_ROWS;

/// WHY refs and by_ref are shared: `mixed` makes a new matrix for the same rows without copying every name.
#[derive(Clone, Debug)]
pub struct VectorSpace {
    pub(crate) info: SpaceInfo,
    refs: Arc<Vec<String>>,
    /// rows * dimensions, row order of `refs`.
    pub(crate) data: Vec<f32>,
    pub(crate) by_ref: Arc<HashMap<String, u32>>,
}

impl VectorSpace {
    /// Checks the description and every row. A ref that appears twice keeps its first row, as the Editor does.
    /// Errors name the space.
    pub fn new(info: SpaceInfo, refs: Vec<String>, data: Vec<f32>) -> Result<Self> {
        check_info(&info)
            .and_then(|()| check_values(&info, refs.len(), &data))
            .map_err(|reason| EngineError::InvalidFile {
                file: info.space.clone(),
                reason,
            })?;
        Ok(Self::from_checked(info, refs, data))
    }

    /// Reads and checks every file of `space_id` in a package folder. WHY apart from the engine: it takes long
    /// and needs no access to it.
    pub fn from_dir(dir: &std::path::Path, space_id: &str) -> Result<Self> {
        crate::vec_file::load(dir, space_id)
    }
    /// The vector files directly in `dir`, described; nothing is loaded. Does not check the folder.
    pub fn list(dir: &std::path::Path) -> Result<Vec<SpaceInfo>> {
        crate::vec_file::spaces(dir)
    }

    /// For input that `check_info` and `check_values` have passed. WHY: the file loader checks per file, to name the wrong one.
    pub(crate) fn from_checked(info: SpaceInfo, refs: Vec<String>, data: Vec<f32>) -> Self {
        let mut space = VectorSpace {
            info,
            refs: Arc::new(refs),
            data,
            by_ref: Arc::default(),
        };
        space.index_refs();
        space
    }

    /// Builds ref -> row and drops later duplicates, compacting in place (no second copy of the matrix).
    fn index_refs(&mut self) {
        let dim = self.info.dimensions;
        // WHY make_mut: nothing else holds them yet, so nothing is copied.
        let refs = Arc::make_mut(&mut self.refs);
        let by_ref = Arc::make_mut(&mut self.by_ref);
        let mut kept = 0usize;
        for i in 0..refs.len() {
            if by_ref.contains_key(&refs[i]) {
                continue;
            }
            if kept != i {
                self.data.copy_within(i * dim..(i + 1) * dim, kept * dim);
                refs.swap(kept, i);
            }
            by_ref.insert(refs[kept].clone(), kept as u32);
            kept += 1;
        }
        refs.truncate(kept);
        self.data.truncate(kept * dim);
        self.info.count = kept;
    }

    /// The same rows with another matrix of the same size.
    pub(crate) fn with_data(&self, data: Vec<f32>) -> Self {
        VectorSpace {
            info: self.info.clone(),
            refs: self.refs.clone(),
            data,
            by_ref: self.by_ref.clone(),
        }
    }

    pub fn id(&self) -> &str {
        &self.info.space
    }
    pub fn info(&self) -> &SpaceInfo {
        &self.info
    }
    pub fn rows(&self) -> usize {
        self.refs.len()
    }

    /// What a query must have been made with.
    pub fn fingerprint(&self) -> Fingerprint {
        let i = &self.info;
        Fingerprint {
            revision: i.model.revision.clone(),
            pooling: i.pooling.clone(),
            normalize: i.normalize,
            metric: i.metric.clone(),
            prefix: i.roles.query.clone(),
            dim: i.dimensions,
            dtype: i.run_dtype.clone(),
        }
    }

    pub fn check_query(&self, q: &Query) -> Result<()> {
        let want = self.fingerprint();
        let diff = want.diff(q.fingerprint);
        if !diff.is_empty() {
            return Err(EngineError::FingerprintMismatch(diff));
        }
        for got in std::iter::once(q.fingerprint.dim).chain(q.vectors.iter().map(Vec::len)) {
            if got != want.dim {
                return Err(EngineError::DimensionMismatch {
                    want: want.dim,
                    got,
                });
            }
        }
        Ok(())
    }

    /// Stage 1: exact scan of every row, one result per query vector.
    pub fn search(&self, q: &Query, o: &SearchOpts) -> Result<Vec<SpaceHits>> {
        if q.vectors.is_empty() || q.vectors.len() > MAX_QUERIES {
            return Err(EngineError::InvalidQuery(format!(
                "{} query vectors, 1 to {MAX_QUERIES} are allowed",
                q.vectors.len()
            )));
        }
        self.check_query(q)?;
        let queries = q
            .vectors
            .iter()
            .map(|v| unit(v))
            .collect::<Result<Vec<_>>>()?;
        let k = o.top_k.min(self.rows());
        let dim = self.info.dimensions;
        // WHY collect before merging: an indexed collect keeps task order, so the merge is deterministic.
        let parts: Vec<Vec<Part>> = self
            .data
            .par_chunks(dim * TASK_ROWS)
            .enumerate()
            .map(|(task, rows)| scan(rows, task * TASK_ROWS, &queries, k))
            .collect();

        let n = self.rows();
        Ok(queries
            .iter()
            .enumerate()
            .map(|(qi, query)| {
                let (mut sum, mut squares, mut best) = (0f64, 0f64, Vec::new());
                for part in &parts {
                    sum += part[qi].sum;
                    squares += part[qi].squares;
                    best.extend_from_slice(&part[qi].best);
                }
                keep_best(&mut best, k);
                best.sort_unstable_by(by_rank);
                let (mean, variance) = if n == 0 {
                    (0.0, 0.0)
                } else {
                    let mean = sum / n as f64;
                    (mean, (squares / n as f64 - mean * mean).max(0.0))
                };
                SpaceHits {
                    hits: best
                        .iter()
                        .map(|&(sim, row)| Candidate {
                            reference: self.refs[row as usize].clone(),
                            sim,
                        })
                        .collect(),
                    refs: o
                        .refs
                        .iter()
                        .map(|r| {
                            self.by_ref.get(r).map(|&row| {
                                let at = row as usize * dim;
                                dot(query, &self.data[at..at + dim])
                            })
                        })
                        .collect(),
                    mean: mean as f32,
                    sd: variance.sqrt() as f32,
                    count: n as u32,
                }
            })
            .collect())
    }

    /// M and efConstruction live in .vec.json (needed to reproduce the index).
    pub fn build_index(&mut self) -> Result<usize> {
        Err(EngineError::Unimplemented("build_index"))
    }
}

/// The rules for the description of a space, from a file or from memory.
pub(crate) fn check_info(i: &SpaceInfo) -> std::result::Result<(), String> {
    if i.storage_dtype != "float32" {
        return Err(format!("storageDtype {:?} is not float32", i.storage_dtype));
    }
    if i.metric != "cosine" {
        return Err(format!("metric {:?} is not cosine", i.metric));
    }
    if !i.normalize {
        return Err("normalize is not true".into());
    }
    if i.dimensions == 0 {
        return Err("dimensions is 0".into());
    }
    Ok(())
}

/// The rules for the rows. Call after `check_info`. WHY apart: in a package the rows are in another file, and
/// the error must name that one.
pub(crate) fn check_values(
    i: &SpaceInfo,
    rows: usize,
    data: &[f32],
) -> std::result::Result<(), String> {
    let dim = i.dimensions;
    if rows.checked_mul(dim) != Some(data.len()) {
        return Err(format!(
            "{} values do not match {rows} rows of {dim}",
            data.len()
        ));
    }
    if u32::try_from(rows).is_err() {
        return Err("too many rows".into());
    }
    for (n, row) in data.chunks_exact(dim).enumerate() {
        if row.iter().any(|x| !x.is_finite()) {
            return Err(format!("row {n} has a value that is not finite"));
        }
        let len = length(row);
        if (len - 1.0).abs() > NORM_TOLERANCE {
            return Err(format!("row {n} has length {len:.4}, not 1"));
        }
    }
    Ok(())
}

fn length(v: &[f32]) -> f64 {
    v.iter()
        .map(|&x| f64::from(x) * f64::from(x))
        .sum::<f64>()
        .sqrt()
}

/// The query scaled to length 1. WHY f64: large finite values must not overflow to infinity.
fn unit(v: &[f32]) -> Result<Vec<f32>> {
    if v.iter().any(|x| !x.is_finite()) {
        return Err(EngineError::InvalidQuery("a value is not finite".into()));
    }
    let len = length(v);
    if len == 0.0 {
        return Err(EngineError::InvalidQuery("the vector has length 0".into()));
    }
    Ok(v.iter().map(|&x| (f64::from(x) / len) as f32).collect())
}

/// WHY eight accumulators: the compiler can vectorise this without target features or unsafe code, and the
/// order of the additions is fixed.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let ((ca, rest_a), (cb, rest_b)) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    let tail: f32 = rest_a.iter().zip(rest_b).map(|(x, y)| x * y).sum();
    let mut acc = [0f32; 8];
    for (x, y) in ca.iter().zip(cb) {
        for i in 0..8 {
            acc[i] += x[i] * y[i];
        }
    }
    acc.iter().sum::<f32>() + tail
}

/// (similarity, row).
type Scored = (f32, u32);

fn by_rank(a: &Scored, b: &Scored) -> Ordering {
    b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))
}

fn keep_best(v: &mut Vec<Scored>, k: usize) {
    if v.len() > k {
        if k > 0 {
            v.select_nth_unstable_by(k - 1, by_rank);
        }
        v.truncate(k);
    }
}

/// What one task found for one query vector.
struct Part {
    sum: f64,
    squares: f64,
    best: Vec<Scored>,
}

fn scan(rows: &[f32], first: usize, queries: &[Vec<f32>], k: usize) -> Vec<Part> {
    let dim = queries[0].len();
    let mut parts: Vec<Part> = queries
        .iter()
        .map(|_| Part {
            sum: 0.0,
            squares: 0.0,
            best: Vec::new(),
        })
        .collect();
    for (block, chunk) in rows.chunks(dim * BLOCK_ROWS).enumerate() {
        for (query, part) in queries.iter().zip(&mut parts) {
            for (i, row) in chunk.chunks_exact(dim).enumerate() {
                let sim = dot(query, row);
                part.sum += f64::from(sim);
                part.squares += f64::from(sim) * f64::from(sim);
                if k > 0 {
                    part.best
                        .push((sim, (first + block * BLOCK_ROWS + i) as u32));
                }
            }
            // WHY at twice k: the list stays bounded and the selection cost is spread over many rows.
            if part.best.len() >= k.saturating_mul(2) {
                keep_best(&mut part.best, k);
            }
        }
    }
    for part in &mut parts {
        keep_best(&mut part.best, k);
    }
    parts
}
