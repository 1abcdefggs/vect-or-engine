// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

//! Names of the fields in package files that the format tables below do not list. The loaders accept such fields
//! (a later 4.x may add some) and return their names.
//! WHY not ignored silently: a typing error in a field name (`sourceID`) would lose data without a word.
//! WHY tables and a second pass, not `#[serde(flatten)]` catch-all fields: flatten does not reach into the untagged
//! edge target, and would add a map to every public struct.
use serde::de::{DeserializeSeed, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::collections::BTreeSet;
use std::fmt;

/// What the format says about one JSON value. The tables follow the structs and vect-or-generate schemas/v4.
pub(crate) enum Shape {
    /// A plain value, or an object the format leaves open: nothing inside is reported.
    Any,
    Object(&'static [(&'static str, Shape)]),
    Array(&'static Shape),
}
use Shape::{Any, Array, Object};

pub(crate) const MANIFEST: Shape = Object(&[
    ("format", Any),
    ("formatVersion", Any),
    (
        "package",
        Object(&[
            ("@id", Any),
            ("label", Any),
            ("version", Any),
            ("license", Any),
            ("email", Any),
            ("subject", Any),
            (
                "requires",
                Array(&Object(&[("ref", Any), ("version", Any), ("url", Any)])),
            ),
        ]),
    ),
    (
        "lexicons",
        Array(&Object(&[
            ("lexicon", Object(&[("ref", Any), ("version", Any)])),
            ("file", Any),
        ])),
    ),
    (
        "sources",
        Array(&Object(&[
            ("id", Any),
            (
                "meta",
                Object(&[
                    ("label", Any),
                    ("url", Any),
                    ("license", Any),
                    ("citation", Any),
                    ("publisher", Any),
                    ("creator", Any),
                    ("version", Any),
                    ("date", Any),
                ]),
            ),
            ("role", Any),
            ("createdBy", Any),
            ("posTagset", Any),
            (
                "original",
                Object(&[
                    ("fileName", Any),
                    ("encoding", Any),
                    ("sha256", Any),
                    ("importSettings", Any),
                ]),
            ),
            ("fetched", Object(&[("from", Any), ("to", Any)])),
        ])),
    ),
    ("distribution", Any),
    (
        "build",
        Object(&[
            ("mode", Any),
            (
                "profile",
                Object(&[("id", Any), ("version", Any), ("hash", Any)]),
            ),
            ("layerMapVersion", Any),
            ("inflectionRule", Object(&[("id", Any), ("version", Any)])),
            (
                "thresholdConfirmations",
                Array(&Object(&[
                    ("threshold", Any),
                    ("model", Any),
                    ("space", Any),
                ])),
            ),
        ]),
    ),
]);

pub(crate) const GRAPH: Shape = Object(&[(
    "edges",
    Array(&Object(&[
        ("from", Any),
        // WHY Object for a string-or-object field: a string has no keys to check.
        (
            "to",
            Object(&[("value", Any), ("unit", Any), ("datatype", Any)]),
        ),
        ("relType", Any),
        ("ctx", Any),
        ("period", Object(&[("from", Any), ("to", Any)])),
        ("attestation", Any),
        (
            "sources",
            Array(&Object(&[("sourceId", Any), ("agrees", Any)])),
        ),
        ("status", Any),
        ("statusDate", Any),
        ("method", Any),
        ("source", Any),
        ("confidenceScore", Any),
        ("similarityScore", Any),
        ("similarityMeasure", Any),
        ("reviewer", Any),
        ("curationRule", Any),
        ("date", Any),
        ("note", Any),
    ])),
)]);

pub(crate) const GROUND_LINE: Shape = Object(&[
    ("sourceId", Any),
    ("location", Object(&[("kind", Any), ("value", Any)])),
    ("text", Any),
    ("sha256", Any),
    ("targets", Array(&Object(&[("id", Any), ("path", Any)]))),
    ("retrievedAt", Any),
    ("revision", Any),
]);

/// `.vec.json`. It lists what vec.schema.json defines, also the fields the engine does not read (modality,
/// cleaningRuleVersion, most of a row): a file that follows the format reports nothing.
pub(crate) const VEC: Shape = Object(&[
    ("space", Any),
    (
        "model",
        Object(&[("id", Any), ("hfId", Any), ("revision", Any)]),
    ),
    ("dimensions", Any),
    ("runDtype", Any),
    ("storageDtype", Any),
    ("pooling", Any),
    ("normalize", Any),
    ("metric", Any),
    ("roles", Object(&[("query", Any), ("passage", Any)])),
    ("modality", Any),
    (
        "textTemplate",
        Object(&[("id", Any), ("version", Any), ("cleaningRuleVersion", Any)]),
    ),
    (
        "rows",
        Array(&Object(&[
            ("ref", Any),
            ("field", Any),
            ("index", Any),
            ("textSha256", Any),
            ("truncated", Any),
        ])),
    ),
]);

/// How many names a result lists.
const MAX_NAMES: usize = 50;

/// Collects the unknown names of one file, without repeats and with array positions left out.
pub(crate) struct Unknown {
    file: String,
    names: BTreeSet<String>,
}

impl Unknown {
    pub(crate) fn new(file: &str) -> Self {
        Unknown {
            file: file.to_string(),
            names: BTreeSet::new(),
        }
    }

    /// Adds the unknown names of one JSON document. Its errors are dropped. WHY: the typed parse reports them.
    pub(crate) fn scan(&mut self, shape: &'static Shape, bytes: &[u8]) {
        let mut json = serde_json::Deserializer::from_slice(bytes);
        let walk = Walk {
            shape,
            path: String::new(),
            found: self,
        };
        let _ = walk.deserialize(&mut json);
    }

    /// Joins the names found in two parts of one file.
    pub(crate) fn merge(mut self, other: Self) -> Self {
        self.names.extend(other.names);
        self
    }

    /// Sorted `<file>: <path>`; past the first 50 one more entry says how many are left.
    pub(crate) fn finish(self) -> Vec<String> {
        let left = self.names.len().saturating_sub(MAX_NAMES);
        let mut list: Vec<String> = self
            .names
            .iter()
            .take(MAX_NAMES)
            .map(|path| format!("{}: {path}", self.file))
            .collect();
        if left > 0 {
            list.push(format!("and {left} more"));
        }
        list
    }
}

/// One value, read along its shape. Nothing of the content is kept.
struct Walk<'a> {
    shape: &'static Shape,
    path: String,
    found: &'a mut Unknown,
}

impl<'de> DeserializeSeed<'de> for Walk<'_> {
    type Value = ();
    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        match self.shape {
            Any => d.deserialize_ignored_any(IgnoredAny).map(|_| ()),
            _ => d.deserialize_any(self),
        }
    }
}

// WHY every scalar is accepted: a wrong type is the typed parse's error, not this pass's.
impl<'de> Visitor<'de> for Walk<'_> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("any JSON value")
    }
    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let Array(item) = self.shape else {
            while seq.next_element::<IgnoredAny>()?.is_some() {}
            return Ok(());
        };
        let path = format!("{}[]", self.path);
        while seq
            .next_element_seed(Walk {
                shape: item,
                path: path.clone(),
                found: &mut *self.found,
            })?
            .is_some()
        {}
        Ok(())
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let fields = match self.shape {
            Object(fields) => Some(*fields),
            _ => None,
        };
        while let Some(key) = map.next_key::<String>()? {
            let path = if self.path.is_empty() {
                key.clone()
            } else {
                format!("{}.{key}", self.path)
            };
            match fields.map(|f| f.iter().find(|(name, _)| *name == key)) {
                Some(Some((_, shape))) => map.next_value_seed(Walk {
                    shape,
                    path,
                    found: &mut *self.found,
                })?,
                Some(None) => {
                    self.found.names.insert(path);
                    map.next_value::<IgnoredAny>()?;
                }
                None => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(())
    }
}
