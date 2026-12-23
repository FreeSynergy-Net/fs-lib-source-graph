# Changelog

Versions follow ADR 0064 (0.N.x: appending = x, a break = N). No tag is set by the work branch.

## 0.0.1 (unreleased)

- First slice: the declared dependency graph of a project from `Cargo.toml` bytes (`Workspace`, `Limits`, `Refused`, `CrateGraph`). Workspace inheritance (`workspace = true`, shared version and edition), path dependencies that name a member, renames (`package =`), target tables, optional, git. No I/O, no process. Written with AI help (Claude Sonnet 5.5, worker).
