//! Pattern: Visitor – walk the module tree of a rustdoc JSON from its root and tie what it finds.
//!
//! Every id is resolved through the file's own maps; an id the file does not hold is counted and the read is refused
//! (never a panic, never a guess). A source path that is not plain and relative is dropped and named, never opened. This
//! module reads bytes only.

mod ids;
mod raw;
mod read;
mod reader;

pub use read::read_rustdoc;
