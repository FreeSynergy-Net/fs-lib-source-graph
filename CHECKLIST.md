# Checklist: fs-lib-source-graph

What is left to complete this repo.

- [ ] first landing: the branch `unreviewed/first-landing` is reviewed and landed
- [ ] S1b rustdoc JSON reader: modules, types, traits, `implements` and `supertrait` edges (an impl is an edge with file and line, no kind of its own); every id resolved through the id map (an unknown id is refused with the count), spans outside the project root dropped and named, doc first lines cleaned of control and direction characters, the supported `format_version` list is data with a row for an unknown version.
- [ ] `Cargo.lock` reader: resolved versions for the crates only depended on.
- [ ] mutation run on `text.rs` and `workspace.rs` (path join, name check).
- [ ] `deny.toml` for the dependency tree (`toml`).
