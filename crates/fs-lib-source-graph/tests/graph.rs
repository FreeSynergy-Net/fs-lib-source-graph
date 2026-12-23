//! Pattern: Specification – what the declared dependencies of a project look like as a graph.

use fs_lib_source_graph::{Class, DependsOn, Limits, Source, Workspace};

fn project(files: &[(&str, &str)]) -> fs_lib_source_graph::CrateGraph {
    let mut project = Workspace::new(Limits::default());
    for (path, text) in files {
        project.add(path, text.as_bytes()).expect("a manifest");
    }
    project.graph().expect("a graph")
}

fn edge<'a>(graph: &'a fs_lib_source_graph::CrateGraph, from: &str, to: &str) -> &'a DependsOn {
    graph
        .edges
        .iter()
        .find(|e| e.from == from && e.to == to)
        .unwrap_or_else(|| panic!("no edge {from} -> {to}"))
}

#[test]
fn classes_targets_options_renames_and_sources_are_kept() {
    let graph = project(&[(
        "Cargo.toml",
        r#"
[package]
name = "app"
version = "1.2.3"
edition = "2024"
[dependencies]
serde = "1"
tiny = { version = "0.3", optional = true }
json = { package = "serde_json", version = "1" }
fresh = { git = "https://example.invalid/fresh" }
[dev-dependencies]
check = "2"
[build-dependencies]
maker = "3"
[target.'cfg(windows)'.dependencies]
winapi = "0.3"
[features]
default = []
extra = ["tiny"]
[lib]
proc-macro = true
"#,
    )]);
    let app = &graph.crates[0];
    assert_eq!((app.name.as_str(), app.member), ("app", true));
    assert_eq!(app.version.as_deref(), Some("1.2.3"));
    assert_eq!(app.edition.as_deref(), Some("2024"));
    assert_eq!(app.kinds, ["proc-macro"]);
    assert_eq!(app.features, ["default", "extra"]);
    assert_eq!(edge(&graph, "app", "serde").class, Class::Normal);
    assert!(edge(&graph, "app", "tiny").optional);
    assert_eq!(edge(&graph, "app", "check").class, Class::Dev);
    assert_eq!(edge(&graph, "app", "maker").class, Class::Build);
    assert_eq!(
        edge(&graph, "app", "winapi").target.as_deref(),
        Some("cfg(windows)")
    );
    assert_eq!(edge(&graph, "app", "fresh").source, Source::Git);
    let renamed = edge(&graph, "app", "serde_json");
    assert_eq!(
        (renamed.rename.as_deref(), renamed.requirement.as_deref()),
        (Some("json"), Some("1"))
    );
    assert!(
        graph
            .crates
            .iter()
            .filter(|c| !c.member)
            .all(|c| c.manifest.is_none())
    );
}

#[test]
fn workspace_inheritance_path_members_and_renamed_paths() {
    let graph = project(&[
        (
            "Cargo.toml",
            r#"
[workspace]
members = ["crates/*"]
[workspace.package]
version = "0.5.0"
edition = "2024"
[workspace.dependencies]
serde = "1"
core = { path = "crates/core" }
"#,
        ),
        (
            "crates/core/Cargo.toml",
            "[package]\nname = \"app-core\"\nversion.workspace = true\nedition.workspace = true\n",
        ),
        (
            "crates/cli/Cargo.toml",
            r#"
[package]
name = "app-cli"
version = "0.1.0"
[dependencies]
core.workspace = true
serde = { workspace = true, optional = true }
other = { path = "../core" }
away = { path = "../../../away" }
"#,
        ),
    ]);
    let core = graph
        .crates
        .iter()
        .find(|c| c.name == "app-core")
        .expect("core");
    assert_eq!(
        (core.version.as_deref(), core.edition.as_deref()),
        (Some("0.5.0"), Some("2024"))
    );
    assert!(
        graph.crates.iter().all(|c| c.name != "core"),
        "the key is not a crate: the path names the member"
    );
    let to_core = graph.edges.iter().filter(|e| e.to == "app-core").count();
    assert_eq!(
        to_core, 2,
        "inherited path and plain path both reach the member"
    );
    let serde = edge(&graph, "app-cli", "serde");
    assert!(serde.optional && serde.requirement.as_deref() == Some("1"));
    let away = edge(&graph, "app-cli", "away");
    assert_eq!(away.source, Source::Path);
    assert!(
        graph.crates.iter().any(|c| c.name == "away" && !c.member),
        "a path outside the project is only a name"
    );
}

#[test]
fn the_order_of_the_manifests_does_not_change_the_graph() {
    let a = (
        "a/Cargo.toml",
        "[package]\nname = \"a\"\n[dependencies]\nb = { path = \"../b\" }\nz = \"1\"\n",
    );
    let b = (
        "b/Cargo.toml",
        "[package]\nname = \"b\"\n[dependencies]\nz = \"1\"\n",
    );
    assert_eq!(project(&[a, b]), project(&[b, a]));
}

#[test]
fn two_workspace_roots_are_chosen_by_depth_and_path_never_by_the_order_added() {
    let top = (
        "Cargo.toml",
        "[workspace]\n[workspace.package]\nversion = \"1.0.0\"\n",
    );
    let nested = (
        "ex/Cargo.toml",
        "[workspace]\n[workspace.package]\nversion = \"2.0.0\"\n",
    );
    let member = (
        "m/Cargo.toml",
        "[package]\nname = \"m\"\nversion.workspace = true\n",
    );
    let one = project(&[top, nested, member]);
    let two = project(&[nested, member, top]);
    assert_eq!(one, two);
    assert_eq!(one.crates[0].version.as_deref(), Some("1.0.0"));
    let tied_a = (
        "a/Cargo.toml",
        "[workspace]\n[workspace.package]\nversion = \"3.0.0\"\n",
    );
    let tied_b = (
        "b/Cargo.toml",
        "[workspace]\n[workspace.package]\nversion = \"4.0.0\"\n",
    );
    let m = (
        "m/Cargo.toml",
        "[package]\nname = \"m\"\nversion.workspace = true\n",
    );
    assert_eq!(project(&[tied_a, tied_b, m]), project(&[tied_b, tied_a, m]));
}
