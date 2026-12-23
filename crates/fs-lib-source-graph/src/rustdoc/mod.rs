//! Pattern: Visitor – walk the module tree of a rustdoc JSON from its root and tie what it finds.
//!
//! Every id is resolved through the file's own maps; an id the file does not hold is counted and the read is refused
//! (never a panic, never a guess). A source path that is not plain and relative is dropped and named, never opened. This
//! module reads bytes only.

mod ids;
mod raw;
mod reader;

use crate::item::ItemGraph;
use crate::limits::{Limits, Refused};
use crate::text::clean;
use raw::{Doc, Head};
use reader::Reader;

/// Read the rustdoc JSON of one crate.
///
/// `formats` is the list of `format_version` numbers this reader may take (data: the module hands it in from its settings).
///
/// # Errors
/// [`Refused`]: the file is over `rustdoc_bytes`, is not rustdoc JSON, has a version outside `formats`, has more items than
/// `items`, nests modules deeper than `depth`, or holds references to ids it does not define.
pub fn read_rustdoc(bytes: &[u8], formats: &[u32], limits: &Limits) -> Result<ItemGraph, Refused> {
    if bytes.len() > limits.rustdoc_bytes {
        return Err(Refused::InputTooLarge {
            path: "rustdoc.json".into(),
            size: bytes.len(),
            limit: limits.rustdoc_bytes,
        });
    }
    let not = |e: serde_json::Error| Refused::NotRustdoc {
        reason: clean(&e.to_string(), limits.text_bytes),
    };
    let head: Head = serde_json::from_slice(bytes).map_err(not)?;
    if !formats.contains(&head.format_version) {
        return Err(Refused::UnsupportedFormat {
            found: head.format_version,
        });
    }
    let doc: Doc = serde_json::from_slice(bytes).map_err(not)?;
    if doc.index.0.len() > limits.items {
        return Err(Refused::TooMany {
            what: "items",
            limit: limits.items,
        });
    }
    Reader::new(&doc, limits)?.read()
}
