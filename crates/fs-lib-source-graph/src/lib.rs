//! Pattern: Builder – the structure of a Rust project as data, read from bytes, running nothing.
//!
//! The crate does no I/O at all: it takes the bytes of `Cargo.toml` files (the adapter reads them through the files door)
//! and answers with a [`CrateGraph`] of the DECLARED dependencies. It starts no process (so no `cargo`, no `rustc`, no
//! build script, no proc macro) and opens no path: a path in a manifest is text that is compared, never followed.
//!
//! Every limit is handed in ([`Limits`]); a project over a limit is refused with the limit and the value
//! ([`Refused`]), never cut silently. Texts of the project are cleaned of control and direction characters.
//!
//! ```
//! use fs_lib_source_graph::{Limits, Workspace};
//!
//! let mut project = Workspace::new(Limits::default());
//! project.add("Cargo.toml", b"[package]\nname = \"app\"\nversion = \"1.0.0\"\n[dependencies]\nserde = \"1\"\n")?;
//! let graph = project.graph()?;
//! assert_eq!(graph.edges.len(), 1);
//! assert_eq!(graph.edges[0].to, "serde");
//! # Ok::<(), fs_lib_source_graph::Refused>(())
//! ```

mod graph;
mod item;
mod limits;
mod lock;
mod manifest;
mod rustdoc;
mod text;
mod workspace;

pub use graph::{Class, CrateGraph, CrateNode, DependsOn, Source};
pub use item::{Dropped, EdgeKind, ItemEdge, ItemGraph, ItemKind, ItemNode};
pub use limits::{Limits, Refused};
pub use rustdoc::read_rustdoc;
pub use workspace::Workspace;
