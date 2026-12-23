//! Pattern: Value Object – the items of one crate, read from its rustdoc JSON.

/// What an item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum ItemKind {
    /// A module (the crate root is one).
    Module,
    /// A struct.
    Struct,
    /// An enum.
    Enum,
    /// A union.
    Union,
    /// A type alias.
    Alias,
    /// A trait.
    Trait,
}

/// How two items are tied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum EdgeKind {
    /// A module holds an item.
    Contains,
    /// A type implements a trait (`from` the type, `to` the trait); the place is the impl block.
    Implements,
    /// A trait needs another trait (`from` the trait, `to` its supertrait).
    Supertrait,
}

/// One item of the crate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemNode {
    /// The path from the crate root (`my_crate::a::S`); the key of the item.
    pub path: String,
    /// What it is.
    pub kind: ItemKind,
    /// `public`, `default`, `crate` or `restricted`.
    pub visibility: String,
    /// The first line of its documentation, cleaned and cut.
    pub doc: String,
    /// The source file, relative to the project root; `None` when there is none or it was dropped.
    pub file: Option<String>,
    /// The line in `file`.
    pub line: Option<u32>,
}

/// One tie between two paths (`to` may lie in another crate: then it is the path the file gives).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ItemEdge {
    /// The path the tie starts at.
    pub from: String,
    /// The path it ends at.
    pub to: String,
    /// The kind of tie.
    pub kind: EdgeKind,
    /// The place of an impl block (`Implements` only).
    pub file: Option<String>,
    /// The line there.
    pub line: Option<u32>,
}

/// Something taken out of the answer, and said so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped {
    /// What was dropped (`span path`).
    pub what: &'static str,
    /// The text that was refused, cleaned and cut.
    pub name: String,
}

/// The items of one crate and how they are tied, in a fixed order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemGraph {
    /// The crate name (the root module).
    pub crate_name: String,
    /// Modules, types and traits, by path.
    pub items: Vec<ItemNode>,
    /// Ties, sorted.
    pub edges: Vec<ItemEdge>,
    /// What was left out of the answer.
    pub dropped: Vec<Dropped>,
}
