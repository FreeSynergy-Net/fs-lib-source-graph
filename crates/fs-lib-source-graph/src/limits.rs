//! Pattern: Specification – what a project may be, as data, and the named refusal when it is more.

use std::fmt;

/// The limits of one read; the adapter takes them from its settings (data), never from code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Bytes of one manifest.
    pub input_bytes: usize,
    /// Bytes of all manifests of one project together.
    pub project_bytes: usize,
    /// Bytes of one rustdoc JSON file.
    pub rustdoc_bytes: usize,
    /// Bytes of the `Cargo.lock`.
    pub lock_bytes: usize,
    /// `[[package]]` entries of the `Cargo.lock`.
    pub lock_packages: usize,
    /// Items of one rustdoc JSON file.
    pub items: usize,
    /// Nesting of modules.
    pub depth: usize,
    /// Bytes of one manifest path.
    pub path_bytes: usize,
    /// Manifests (crates) of one project.
    pub crates: usize,
    /// Dependency lines of all manifests together.
    pub edges: usize,
    /// Bytes of one text of the project (name, version, feature, target) after cleaning.
    pub text_bytes: usize,
    /// Features of one crate.
    pub features: usize,
    /// Entries of the `dropped` list of one answer (the rest is counted in one last entry).
    pub dropped: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            input_bytes: 1 << 20,
            project_bytes: 64 << 20,
            rustdoc_bytes: 64 << 20,
            lock_bytes: 16 << 20,
            lock_packages: 50_000,
            items: 500_000,
            depth: 128,
            path_bytes: 1024,
            crates: 2_000,
            edges: 100_000,
            text_bytes: 256,
            features: 1_000,
            dropped: 100,
        }
    }
}

/// Why a project (or one manifest) is not read. Names the limit and the value, so the person sees how far it went.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refused {
    /// A manifest is bigger than `input_bytes`.
    InputTooLarge {
        path: String,
        size: usize,
        limit: usize,
    },
    /// More of something than the limit allows.
    TooMany { what: &'static str, limit: usize },
    /// The bytes are not a manifest this crate can read (text of the parser, cleaned).
    NotAManifest { path: String, reason: String },
    /// A crate name that is not a crate name (empty, too long, or characters outside `[A-Za-z0-9_-]`).
    BadName { path: String },
    /// Two manifests claim the same package name.
    Duplicate { name: String },
    /// The bytes are not a `Cargo.lock` this crate can read (text of the parser, cleaned).
    NotALock { path: String, reason: String },
    /// The bytes are not rustdoc JSON this crate can read (text of the parser, cleaned).
    NotRustdoc { reason: String },
    /// A rustdoc `format_version` that is not in the supported list (the list is data).
    UnsupportedFormat { found: u32 },
    /// Items that point at an id the file does not hold; nothing is guessed.
    UnknownIds { count: usize },
    /// A second manifest at a path that is already taken.
    DuplicatePath { path: String },
    /// A manifest handed in under a path with a dot segment or an absolute root (`..`, `/etc`): not a path of the project.
    PathOutside { path: String },
}

impl fmt::Display for Refused {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InputTooLarge { path, size, limit } => {
                write!(to, "{path}: {size} bytes is over the limit of {limit}")
            }
            Self::TooMany { what, limit } => write!(to, "more {what} than the limit of {limit}"),
            Self::NotAManifest { path, reason } => write!(to, "{path}: not a manifest: {reason}"),
            Self::BadName { path } => write!(to, "{path}: the package name is not a crate name"),
            Self::Duplicate { name } => write!(to, "two manifests name the package {name}"),
            Self::NotALock { path, reason } => write!(to, "{path}: not a lock file: {reason}"),
            Self::NotRustdoc { reason } => write!(to, "not rustdoc JSON: {reason}"),
            Self::UnsupportedFormat { found } => {
                write!(to, "rustdoc format version {found} is not supported")
            }
            Self::UnknownIds { count } => {
                write!(to, "{count} reference(s) to an id the file does not hold")
            }
            Self::DuplicatePath { path } => {
                write!(to, "{path}: a manifest was already handed in at this path")
            }
            Self::PathOutside { path } => write!(to, "{path}: not a path inside the project"),
        }
    }
}

impl std::error::Error for Refused {}
