// Copyright (c) 2026 1abcdefggs
// SPDX-License-Identifier: MIT
// https://github.com/1abcdefggs/vect-or-engine

use thiserror::Error;

pub type Result<T> = std::result::Result<T, EngineError>;

#[derive(Debug, Error, PartialEq)]
pub enum EngineError {
    /// Skeleton marker: the entry point exists but has no body yet.
    #[error("not implemented yet: {0}")]
    Unimplemented(&'static str),
    /// The file's format is not decided yet (L7 / L9 / L10).
    #[error("format undecided (provisional): {0}")]
    Provisional(&'static str),
    #[error("package not opened: call open_package first")]
    PackageNotOpened,
    #[error("required loader not run: {0}")]
    LoaderMissing(&'static str),
    #[error("space not found: {0}")]
    SpaceNotFound(String),
    #[error("query dimension {got} does not match space dimension {want}")]
    DimensionMismatch { want: usize, got: usize },
    /// Query-side fingerprint differs from .vec.json; search must stop (decided 2026-12-18).
    #[error("embedding fingerprint mismatch in: {0:?}")]
    FingerprintMismatch(Vec<&'static str>),
    /// A file name from a package tried to leave the package root (absolute, `..`, empty or drive-prefixed).
    #[error("unsafe file name in package: {0}")]
    UnsafePath(String),
    /// A package file does not match its v4 schema (or is not valid JSON). `file` is the package-relative name.
    #[error("invalid {file}: {reason}")]
    InvalidFile { file: String, reason: String },
    #[error("io: {0}")]
    Io(String),
}
