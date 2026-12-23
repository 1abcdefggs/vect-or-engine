// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! `<id>.<space>.vec.json` + `<id>.<space>.vec.safetensors` (vect-or-generate core/v4/vec).
//! WHY read, not mmap: Studio replaces the package folder with a rename, and Windows cannot replace a mapped file.
use crate::error::{EngineError, Result};
use crate::package::DirSource;
use crate::unknown::{self, Unknown};
use crate::vectors::{check_info, check_values, SpaceInfo, VectorSpace};
use safetensors::{Dtype, SafeTensors};
use serde::de::{DeserializeOwned, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer as _};
use sha2::{Digest, Sha256};
use std::path::Path;

const JSON_SUFFIX: &str = ".vec.json";
const TENSOR_SUFFIX: &str = ".vec.safetensors";
const TENSOR: &str = "vectors";

#[derive(Deserialize)]
struct VecJson<R> {
    #[serde(flatten)]
    info: SpaceInfo,
    rows: Vec<R>,
}

/// Only the ref is needed. WHY not `index`: it counts texts within one field, it is not a matrix row.
#[derive(Deserialize)]
struct Row {
    #[serde(rename = "ref")]
    reference: String,
}

fn invalid(file: &str, reason: impl ToString) -> EngineError {
    EngineError::InvalidFile {
        file: file.to_string(),
        reason: reason.to_string(),
    }
}

/// Names of the `*.vec.json` files directly in `dir`, sorted.
fn json_names(dir: &Path) -> Result<Vec<String>> {
    let io = |e: std::io::Error| EngineError::Io(e.to_string());
    let mut names = Vec::new();
    for entry in std::fs::read_dir(dir).map_err(io)? {
        let entry = entry.map_err(io)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(JSON_SUFFIX) && entry.path().is_file() {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

fn read(dir: &Path, name: &str) -> Result<Vec<u8>> {
    let path = DirSource {
        root: dir.to_path_buf(),
    }
    .resolve(name)?;
    std::fs::read(path).map_err(|e| invalid(name, e))
}

fn parse<R: DeserializeOwned>(name: &str, bytes: &[u8]) -> Result<VecJson<R>> {
    let mut json: VecJson<R> = serde_json::from_slice(bytes).map_err(|e| invalid(name, e))?;
    json.info.count = json.rows.len();
    Ok(json)
}

/// The `space` field alone; None when it cannot be read. WHY read by itself: a damaged file of another space must
/// not stop a load.
fn space_of(bytes: &[u8]) -> Option<String> {
    struct Find<'a>(&'a mut Option<String>);
    impl<'de> Visitor<'de> for Find<'_> {
        type Value = ();
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("an object")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> std::result::Result<(), A::Error> {
            while let Some(key) = map.next_key::<String>()? {
                if key == "space" {
                    *self.0 = Some(map.next_value()?);
                    break;
                }
                map.next_value::<IgnoredAny>()?;
            }
            Ok(())
        }
    }
    let mut space = None;
    // WHY the result is dropped: stopping at the field leaves the object unread, which serde_json reports.
    let _ = serde_json::Deserializer::from_slice(bytes).deserialize_map(Find(&mut space));
    space
}

pub(crate) fn spaces(dir: &Path) -> Result<Vec<SpaceInfo>> {
    json_names(dir)?
        .iter()
        .map(|name| {
            let bytes = read(dir, name)?;
            let mut info = parse::<IgnoredAny>(name, &bytes)?.info;
            let mut found = Unknown::new(name);
            found.scan(&unknown::VEC, &bytes);
            info.unknown_fields = found.finish();
            Ok(info)
        })
        .collect()
}

/// Loads every file of `space_id`. A package with several lexicons can hold one file per lexicon for the same
/// space; their rows follow each other in file name order, as the Editor reads them.
pub(crate) fn load(dir: &Path, space_id: &str) -> Result<VectorSpace> {
    let mut head: Option<SpaceInfo> = None;
    let (mut refs, mut data) = (Vec::new(), Vec::<f32>::new());
    // WHY every json is opened: a space id can hold characters a file name cannot ("org/model"), so the name is
    // only a label. A package has one or two spaces.
    for name in &json_names(dir)? {
        let bytes = read(dir, name)?;
        // WHY a file without a readable space goes on to fail: skipping it could lose rows silently.
        if space_of(&bytes).is_some_and(|space| space != space_id) {
            continue;
        }
        let json: VecJson<Row> = parse(name, &bytes)?;
        let file_refs: Vec<String> = json.rows.into_iter().map(|r| r.reference).collect();
        check_info(&json.info).map_err(|reason| invalid(name, reason))?;
        let tensor = tensor_name(name);
        let values = read_tensor(dir, &tensor, &json.info, &file_refs)?;
        check_values(&json.info, file_refs.len(), &values)
            .map_err(|reason| invalid(&tensor, reason))?;
        match &head {
            Some(h) if !same_build(h, &json.info) => {
                return Err(invalid(name, "model, dimensions, pooling, prefix or text template differ from the other files of this space"));
            }
            Some(_) => {}
            None => head = Some(json.info),
        }
        refs.extend(file_refs);
        // WHY move the first file's values: the usual package has one file, so the matrix is not copied.
        if data.is_empty() {
            data = values;
        } else {
            data.extend(values);
        }
    }
    let head = head.ok_or_else(|| EngineError::SpaceNotFound(space_id.to_string()))?;
    Ok(VectorSpace::from_checked(head, refs, data))
}

fn same_build(a: &SpaceInfo, b: &SpaceInfo) -> bool {
    a.model.id == b.model.id
        && a.model.revision == b.model.revision
        && a.dimensions == b.dimensions
        && a.pooling == b.pooling
        && a.roles == b.roles
        // WHY: rows made from differently built texts do not compare.
        && a.text_template == b.text_template
}

/// The tensor file beside a json: the same name with the other ending.
fn tensor_name(json_name: &str) -> String {
    format!(
        "{}{TENSOR_SUFFIX}",
        json_name.strip_suffix(JSON_SUFFIX).unwrap_or(json_name)
    )
}

/// The values of tensor file `name`, after checking that it belongs to the json.
fn read_tensor(dir: &Path, name: &str, info: &SpaceInfo, refs: &[String]) -> Result<Vec<f32>> {
    let bytes = read(dir, name)?;
    let bad = |reason: String| invalid(name, reason);
    let (_, header) = SafeTensors::read_metadata(&bytes).map_err(|e| bad(e.to_string()))?;
    let meta = header.metadata().clone().unwrap_or_default();
    let rows_sha: String = Sha256::digest(refs.join("\n").as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    for (key, want) in [
        ("space", &info.space),
        ("modelId", &info.model.id),
        ("revision", &info.model.revision),
        ("rowsSha256", &rows_sha),
    ] {
        if meta.get(key) != Some(want) {
            return Err(bad(format!("metadata {key} differs from the json")));
        }
    }
    // WHY deserialize: it checks that offsets, shape and byte length of every tensor agree.
    let tensors = SafeTensors::deserialize(&bytes).map_err(|e| bad(e.to_string()))?;
    let t = tensors.tensor(TENSOR).map_err(|e| bad(e.to_string()))?;
    if t.dtype() != Dtype::F32 {
        return Err(bad(format!("tensor {TENSOR} is {:?}, not F32", t.dtype())));
    }
    if t.shape() != [refs.len(), info.dimensions] {
        return Err(bad(format!(
            "tensor shape {:?} is not [{}, {}]",
            t.shape(),
            refs.len(),
            info.dimensions
        )));
    }
    // WHY from_le_bytes: the data has no alignment guarantee, and the format is little-endian.
    Ok(t.data()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect())
}
