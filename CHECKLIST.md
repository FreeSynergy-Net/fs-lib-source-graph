# Checklist: fs-lib-source-graph

What is left to complete this repo.

- [ ] first landing: the branch `unreviewed/first-landing` is reviewed and landed
- [x] S1b rustdoc JSON reader (23.12.): `read_rustdoc(bytes, formats, limits)`: modules, structs, enums, unions, aliases, traits; ties `contains`, `implements` (file and line of the impl block; no synthetic, blanket or inherent impl) and `supertrait`; every id resolved through the file's own maps (unknown ids counted and refused), span paths that are not plain and relative dropped and named, doc first lines cleaned and cut, the supported `format_version` list is data. Real fixture: format 61 from rustc 1.99.1. Left: `use` re-exports, associated items, generics.
- [ ] `Cargo.lock` reader: resolved versions for the crates only depended on.
- [ ] mutation run on `text.rs` and `workspace.rs` (path join, name check).
- [ ] `deny.toml` for the dependency tree (`toml`).
