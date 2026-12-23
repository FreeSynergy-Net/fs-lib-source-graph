//! Pattern: Guard – ids, names and kinds of a rustdoc file: only what cannot be forged is let through.

use std::collections::HashMap;

use super::raw::Item;
use crate::item::ItemKind;
use crate::limits::Refused;

/// What an id resolves to.
pub(super) enum Found {
    /// A path that is safe to put in an answer.
    Path(String),
    /// The file does not define the id.
    Unknown,
    /// A path of another crate with a segment that is not an identifier (cleaned text, for the `dropped` list).
    Hostile(String),
}

/// The id a key names. Only the canonical spelling counts: `1`, never `01` or `+1`, which would name the same item twice.
pub(super) fn id_of(key: &str) -> Result<u32, Refused> {
    let not = || Refused::NotRustdoc {
        reason: "an id key is not a plain number".into(),
    };
    let id: u32 = key.parse().map_err(|_| not())?;
    if id.to_string() == key {
        Ok(id)
    } else {
        Err(not())
    }
}

/// A name that may be a path segment: a Rust identifier (`r#` allowed), so that a name can never forge `a::b` or be empty.
pub(super) fn is_identifier(name: &str, limit: usize) -> bool {
    let name = name.strip_prefix("r#").unwrap_or(name);
    let mut chars = name.chars();
    name.len() <= limit
        && chars.next().is_some_and(|c| c == '_' || c.is_alphabetic())
        && chars.all(|c| c == '_' || c.is_alphanumeric())
}

/// Every id once: a key that is repeated in the file is refused, because a map would let one of them win by hash order.
pub(super) fn by_id<'a, T>(
    pairs: &'a [(String, T)],
    twice: &'static str,
) -> Result<HashMap<u32, &'a T>, Refused> {
    let mut map = HashMap::new();
    for (key, value) in pairs {
        if map.insert(id_of(key)?, value).is_some() {
            return Err(Refused::NotRustdoc {
                reason: twice.into(),
            });
        }
    }
    Ok(map)
}

pub(super) fn kind_of(item: &Item) -> Option<ItemKind> {
    let inner = &item.inner;
    if item.crate_id != 0 {
        return None;
    }
    if inner.module.is_some() {
        Some(ItemKind::Module)
    } else if inner.structure.is_some() {
        Some(ItemKind::Struct)
    } else if inner.enumeration.is_some() {
        Some(ItemKind::Enum)
    } else if inner.union.is_some() {
        Some(ItemKind::Union)
    } else if inner.type_alias.is_some() {
        Some(ItemKind::Alias)
    } else if inner.tr.is_some() {
        Some(ItemKind::Trait)
    } else {
        None
    }
}
