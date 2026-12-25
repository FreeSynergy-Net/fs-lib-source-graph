# Checklist: fs-lib-source-graph

What is left to complete this repo.

- [ ] first landing: the branch `unreviewed/first-landing` is reviewed and landed
- [x] S1b rustdoc JSON reader (23.12.): `read_rustdoc(bytes, formats, limits)`: modules, structs, enums, unions, aliases, traits; ties `contains`, `implements` (file and line of the impl block; no synthetic, blanket or inherent impl) and `supertrait`; every id resolved through the file's own maps (unknown ids counted and refused), span paths that are not plain and relative dropped and named, doc first lines cleaned and cut, the supported `format_version` list is data. Real fixture: format 61 from rustc 1.99.1. Left: `use` re-exports, associated items, generics.
- [x] `Cargo.lock` reader: resolved versions for the crates only depended on (25.12., `Workspace::add_lock`, `CrateNode::locked`, tests/lock.rs).
- [ ] mutation run on `text.rs` and `workspace.rs` (path join, name check).
- [ ] `deny.toml` for the dependency tree (`toml`).
- [x] (23.12., local c8/source-graph-cards) A3 card 1: path segments of OTHER crates (from `paths`) are only cleaned; apply `is_identifier` per segment and drop or name the rest, so `a::b` cannot shape the target text of a tie.
- [ ] A3 card 2: an id outside `paths` refuses the whole file; run it on rustdoc output of a std-heavy crate and decide whether such ids become a named `dropped` entry instead. Measured 23.12. on this crate's own output (397 KB): it reads (1 item, 85 ties).
- [ ] Facade crates: without `--document-private-items` rustdoc strips private modules and the root lists only `use` items, so a crate that re-exports everything gives (almost) no items. Follow `use` items (re-export name and target id), or say in the form that the human-only run must document private items.
- [ ] security-list.toml: this repo goes onto the list before the first TAG (C7 card).
- [ ] 25.12. Objects direction (owner): the facts this lib reads are the data of kinds that the module `fs-module-source` writes as OBJECTS (project, crate, module, type, trait, edge); a code file is a text object whose parts (items with file and line) are objects that point back at it, so an edit, a comment or an AI proposal (`Annotation`, motivation Editing) addresses an item by its id, not by a text offset. This lib stays pure (bytes in, data out, no ids of the object layer); the id mapping is the module's job. Details later (user); no code here for it.
- [ ] 25.12. `Cargo.lock` follow-up: the versions are sorted as TEXT (`0.10.0` before `0.9.0`); an ordering by semver needs a parser we do not have; if the form wants "the newest", card it with a crate choice (a `semver` parse behind the same limits), never guess in the module.
- [ ] 25.12. The adapter of `fs-module-source` reads `Cargo.lock` through the files door (`files.content.get`, text, size cap) and calls `add_lock` with the project-relative path; a lock file read as the caller, never as the module seat.
