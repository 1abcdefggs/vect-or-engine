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
    /// manifest.json is not a package this engine reads. "-" stands for a missing marker.
    #[error("unknown package format: format {format}, formatVersion {version}")]
    UnknownFormat { format: String, version: String },
    /// A query vector that cannot be scored, or a wrong number of them.
    #[error("invalid query: {0}")]
    InvalidQuery(String),
    /// Arguments that do not fit together; nothing was changed.
    #[error("invalid argument: {0}")]
    InvalidArg(String),
    /// open_package ran between the start of a load and its end (the loaded space belongs to what was open before),
    /// or the space was replaced while `mix_rows` made its sums.
    #[error("the package or the space changed during the call")]
    PackageChanged,
    #[error("not the folder of the opened package: {0}")]
    FolderMismatch(String),
    #[error("io: {0}")]
    Io(String),
}

impl EngineError {
    /// Stable code for callers: the variant name. WHY: messages may be reworded, codes may not.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unimplemented(_) => "Unimplemented",
            Self::Provisional(_) => "Provisional",
            Self::PackageNotOpened => "PackageNotOpened",
            Self::LoaderMissing(_) => "LoaderMissing",
            Self::SpaceNotFound(_) => "SpaceNotFound",
            Self::DimensionMismatch { .. } => "DimensionMismatch",
            Self::FingerprintMismatch(_) => "FingerprintMismatch",
            Self::UnsafePath(_) => "UnsafePath",
            Self::InvalidFile { .. } => "InvalidFile",
            Self::UnknownFormat { .. } => "UnknownFormat",
            Self::InvalidQuery(_) => "InvalidQuery",
            Self::InvalidArg(_) => "InvalidArg",
            Self::PackageChanged => "PackageChanged",
            Self::FolderMismatch(_) => "FolderMismatch",
            Self::Io(_) => "Io",
        }
    }
}
