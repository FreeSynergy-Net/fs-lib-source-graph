# fs-lib-source-graph

A small library: the structure of a Rust project as data. It reads the bytes of `Cargo.toml` files and answers with the crates and the DECLARED dependencies (normal, dev, build, target-specific, optional, renamed, path, git, workspace-inherited). Not released yet.

It runs nothing: no `cargo`, no `rustc`, no build script, no proc macro, and it does no I/O at all (the caller hands in bytes and limits). A path in a manifest is text that is compared, never opened. Every text of the project loses control and direction characters; every limit is data (the bytes and dependency lines count for the whole project, not per manifest) and a refusal names the limit and the value. What was read before a refusal is kept by the adapter that calls this library, not by the library.

## For developers

- Crate `fs-lib-source-graph`: `Workspace::new(Limits)`, `add(path, bytes)`, `graph() -> CrateGraph` (`crates`, `edges`).
- Used by the module `fs-module-source` (the module reads the files through the files door; this library never touches a file).
- Feature unification and resolved versions are NOT here (they need `cargo`); a given `cargo metadata` file may come later.
- Licence: MIT OR Apache-2.0.

Written with AI help (Claude Sonnet 5.5, worker C8).
