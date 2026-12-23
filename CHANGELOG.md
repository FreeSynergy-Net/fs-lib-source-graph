# Changelog

Versions follow ADR 0064 (0.N.x: appending = x, a break = N). No tag is set by the work branch.

## 0.0.1 (unreleased)

- First slice: the declared dependency graph of a project from `Cargo.toml` bytes (`Workspace`, `Limits`, `Refused`, `CrateGraph`). Workspace inheritance (`workspace = true`, shared version and edition), path dependencies that name a member, renames (`package =`), target tables, optional, git. No I/O, no process. Written with AI help (Claude Sonnet 5.5, worker).
- Limits for the whole project: `project_bytes` (all manifests together) and `path_bytes`; the dependency-line total is checked in `add`, so a refusal comes before the memory is spent. Two `[workspace]` roots are chosen by depth then path, never by the order added. `Class`, `Source` and `Refused` are `#[non_exhaustive]`; a second manifest at one path is refused (`DuplicatePath`).
- `read_rustdoc`: the items of one crate from its rustdoc JSON (`ItemGraph`, `ItemNode`, `ItemEdge`): modules, types, traits, `contains`, `implements`, `supertrait`. The list of supported `format_version` numbers is handed in. New limits `rustdoc_bytes`, `items`, `depth`. Written with AI help (Claude Sonnet 5.5, worker).
- A path of another crate (from the file's `paths`) with a segment that is not an identifier is no longer put into a tie: the tie is left out and the path is named in `dropped` (`outside path`), cleaned and cut. Written with AI help (Claude Sonnet 5.5, worker).
- The `dropped` list of an answer is bounded (`Limits::dropped`, default 100): the rest is only counted and one last entry (`not listed`) says how many more. A file with a million bad names cannot make the answer as big as itself. Written with AI help (Claude Sonnet 5.5, worker).
