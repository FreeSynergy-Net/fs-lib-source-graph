//! Pattern: Anti-Corruption Layer – the rustdoc JSON as far as this crate reads it; every other field is skipped unread.

use std::fmt;
use std::marker::PhantomData;

use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

#[derive(Deserialize)]
pub(super) struct Head {
    pub format_version: u32,
}

#[derive(Deserialize)]
pub(super) struct Doc {
    pub root: u32,
    pub index: Pairs<Item>,
    #[serde(default = "Pairs::none")]
    pub paths: Pairs<Summary>,
}

/// A JSON object kept as its pairs, in file order: a repeated key is NOT merged here (a map would let the last one win, and
/// which one that is must never depend on a hash order); the reader refuses it.
pub(super) struct Pairs<T>(pub Vec<(String, T)>);

impl<T> Pairs<T> {
    fn none() -> Self {
        Self(Vec::new())
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Pairs<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Collect<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Collect<T> {
            type Value = Pairs<T>;
            fn expecting(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
                to.write_str("an object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Pairs<T>, A::Error> {
                let mut pairs = Vec::new();
                while let Some(pair) = map.next_entry::<String, T>()? {
                    pairs.push(pair);
                }
                Ok(Pairs(pairs))
            }
        }
        from.deserialize_map(Collect(PhantomData))
    }
}

/// An item of another crate: only its path is known.
#[derive(Deserialize)]
pub(super) struct Summary {
    pub path: Vec<String>,
}

#[derive(Deserialize)]
pub(super) struct Item {
    pub name: Option<String>,
    #[serde(default)]
    pub crate_id: u32,
    pub span: Option<Span>,
    pub visibility: Option<Visibility>,
    pub docs: Option<String>,
    pub inner: Inner,
}

#[derive(Deserialize)]
pub(super) struct Span {
    pub filename: String,
    pub begin: (u32, u32),
}

/// `"public"`, `"default"`, `"crate"` or a table (`restricted`).
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Visibility {
    Word(String),
    Other(IgnoredAny),
}

/// The kind of an item is the one key that is present.
#[derive(Deserialize)]
pub(super) struct Inner {
    pub module: Option<Module>,
    #[serde(rename = "struct")]
    pub structure: Option<IgnoredAny>,
    #[serde(rename = "enum")]
    pub enumeration: Option<IgnoredAny>,
    pub union: Option<IgnoredAny>,
    pub type_alias: Option<IgnoredAny>,
    #[serde(rename = "trait")]
    pub tr: Option<Trait>,
    #[serde(rename = "impl")]
    pub implementation: Option<Impl>,
}

#[derive(Deserialize)]
pub(super) struct Module {
    #[serde(default)]
    pub items: Vec<u32>,
}

#[derive(Deserialize)]
pub(super) struct Trait {
    #[serde(default)]
    pub bounds: Vec<Bound>,
}

#[derive(Deserialize)]
pub(super) struct Bound {
    pub trait_bound: Option<TraitBound>,
}

#[derive(Deserialize)]
pub(super) struct TraitBound {
    #[serde(rename = "trait")]
    pub target: Reference,
}

#[derive(Deserialize)]
pub(super) struct Reference {
    pub id: u32,
}

#[derive(Deserialize)]
pub(super) struct Impl {
    #[serde(rename = "trait")]
    pub tr: Option<Reference>,
    #[serde(rename = "for")]
    pub target: Type,
    #[serde(default)]
    pub is_synthetic: bool,
    #[serde(rename = "blanket_impl")]
    pub blanket: Option<IgnoredAny>,
}

#[derive(Deserialize)]
pub(super) struct Type {
    pub resolved_path: Option<Reference>,
}
