//! Pattern: Value Object – the answer: crates and the dependencies they declare.

/// How a dependency is used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Class {
    /// `[dependencies]`.
    Normal,
    /// `[dev-dependencies]`.
    Dev,
    /// `[build-dependencies]`.
    Build,
}

/// Where a dependency says it comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Source {
    /// A registry (a version requirement, or nothing).
    Registry,
    /// A path (a crate of the same project, or a place outside it).
    Path,
    /// A git address.
    Git,
}

/// One crate: a member of the project (`member`) or one the project depends on (name only).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrateNode {
    /// The package name.
    pub name: String,
    /// The declared version (also when inherited from the workspace).
    pub version: Option<String>,
    /// The declared edition (also when inherited).
    pub edition: Option<String>,
    /// What the manifest declares: `lib`, `proc-macro`, `bin`. Cargo's discovery of `src/main.rs` needs the files, which
    /// this crate never sees: a crate that declares nothing has an empty list.
    pub kinds: Vec<String>,
    /// The names of the declared features.
    pub features: Vec<String>,
    /// The versions the lock file resolved for this package name, each once, sorted as text (empty without a lock, or when the
    /// lock does not name it). Several versions stay several: which one a crate uses is cargo's resolution, not read here.
    pub locked: Vec<String>,
    /// `true` for a crate whose manifest was handed in.
    pub member: bool,
    /// The manifest path as it was handed in (`None` for a crate that is only depended on).
    pub manifest: Option<String>,
}

/// One declared dependency: `from` needs `to`. Names are package names (a rename is in `rename`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DependsOn {
    /// The crate that declares the dependency.
    pub from: String,
    /// The package depended on.
    pub to: String,
    /// Normal, dev or build.
    pub class: Class,
    /// `optional = true`.
    pub optional: bool,
    /// The `cfg(..)` or target triple of a target-specific table.
    pub target: Option<String>,
    /// The key the manifest uses when it differs from the package name (`package = ".."`).
    pub rename: Option<String>,
    /// The declared version requirement (also when inherited).
    pub requirement: Option<String>,
    /// Registry, path or git.
    pub source: Source,
}

/// The crates and the declared dependencies of a project, in a fixed order (by name, then by the edge fields).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CrateGraph {
    /// Members first, then the crates only depended on.
    pub crates: Vec<CrateNode>,
    /// The dependency lines.
    pub edges: Vec<DependsOn>,
}
