//! Pattern: Specification – what the `Cargo.lock` adds to the graph (resolved versions only) and what it may not do.

use fs_lib_source_graph::{CrateGraph, Limits, Refused, Workspace};

const MANIFEST: &str = "[package]\nname = \"app\"\nversion = \"1.0.0\"\n[dependencies]\nserde = \"1\"\nrand = \"0.8\"\n";

fn graph_with(lock: &str, limits: Limits) -> Result<CrateGraph, Refused> {
    let mut project = Workspace::new(limits);
    project.add("Cargo.toml", MANIFEST.as_bytes())?;
    project.add_lock("Cargo.lock", lock.as_bytes())?;
    project.graph()
}

fn locked<'a>(graph: &'a CrateGraph, name: &str) -> &'a [String] {
    &graph
        .crates
        .iter()
        .find(|c| c.name == name)
        .expect("a crate")
        .locked
}

#[test]
fn the_lock_names_the_resolved_versions_of_the_crates_only_depended_on() {
    let graph = graph_with(
        "version = 4\n[[package]]\nname = \"serde\"\nversion = \"1.0.210\"\nsource = \"registry+https://x\"\n[[package]]\nname = \"rand\"\nversion = \"0.8.5\"\n[[package]]\nname = \"app\"\nversion = \"1.0.0\"\n",
        Limits::default(),
    )
    .expect("a graph");
    assert_eq!(locked(&graph, "serde"), ["1.0.210"]);
    assert_eq!(locked(&graph, "rand"), ["0.8.5"]);
    assert_eq!(
        locked(&graph, "app"),
        ["1.0.0"],
        "the member is in the lock too"
    );
}

#[test]
fn several_versions_of_one_name_stay_several_sorted_and_once() {
    let graph = graph_with(
        "[[package]]\nname = \"rand\"\nversion = \"0.9.0\"\n[[package]]\nname = \"rand\"\nversion = \"0.8.5\"\n[[package]]\nname = \"rand\"\nversion = \"0.8.5\"\n",
        Limits::default(),
    )
    .expect("a graph");
    assert_eq!(locked(&graph, "rand"), ["0.8.5", "0.9.0"]);
}

#[test]
fn the_lock_adds_no_crate_and_no_edge() {
    let with = graph_with(
        "[[package]]\nname = \"ghost\"\nversion = \"9.9.9\"\n",
        Limits::default(),
    )
    .expect("a graph");
    let mut plain = Workspace::new(Limits::default());
    plain
        .add("Cargo.toml", MANIFEST.as_bytes())
        .expect("a manifest");
    let without = plain.graph().expect("a graph");
    assert_eq!(with.edges, without.edges);
    assert_eq!(with.crates.len(), without.crates.len());
    assert!(with.crates.iter().all(|c| c.name != "ghost"));
}

#[test]
fn no_lock_means_an_empty_list() {
    let mut plain = Workspace::new(Limits::default());
    plain
        .add("Cargo.toml", MANIFEST.as_bytes())
        .expect("a manifest");
    let graph = plain.graph().expect("a graph");
    assert!(graph.crates.iter().all(|c| c.locked.is_empty()));
}

#[test]
fn a_package_without_a_plain_name_or_a_version_is_dropped_and_texts_are_cleaned() {
    let graph = graph_with(
        "[[package]]\nname = \"bad name\"\nversion = \"1\"\n[[package]]\nname = \"rand\"\n[[package]]\nname = \"serde\"\nversion = \"1.0\\u202E.1\"\n",
        Limits::default(),
    )
    .expect("a graph");
    assert_eq!(locked(&graph, "rand"), [] as [String; 0]);
    assert_eq!(
        locked(&graph, "serde"),
        ["1.0.1"],
        "the direction mark is gone"
    );
}

#[test]
fn hostile_locks_are_refused_with_a_named_reason() {
    let small = Limits {
        lock_bytes: 20,
        ..Limits::default()
    };
    assert!(matches!(
        graph_with(
            "[[package]]\nname = \"serde\"\nversion = \"1.0.210\"\n",
            small
        ),
        Err(Refused::InputTooLarge { limit: 20, .. })
    ));
    let few = Limits {
        lock_packages: 1,
        ..Limits::default()
    };
    assert!(matches!(
        graph_with(
            "[[package]]\nname = \"a\"\nversion = \"1\"\n[[package]]\nname = \"b\"\nversion = \"1\"\n",
            few
        ),
        Err(Refused::TooMany {
            what: "lock packages",
            limit: 1
        })
    ));
    for text in ["package = 3", "not toml [[", "package = [1, 2]"] {
        assert!(
            matches!(
                graph_with(text, Limits::default()),
                Err(Refused::NotALock { .. })
            ),
            "{text}"
        );
    }
}

#[test]
fn the_lock_counts_toward_the_project_and_comes_once_under_a_plain_path() {
    let tight = Limits {
        project_bytes: MANIFEST.len() + 5,
        ..Limits::default()
    };
    assert!(matches!(
        graph_with("[[package]]\nname = \"serde\"\nversion = \"1\"\n", tight),
        Err(Refused::TooMany {
            what: "manifest bytes",
            ..
        })
    ));
    let mut project = Workspace::new(Limits::default());
    project.add_lock("Cargo.lock", b"").expect("the first lock");
    assert!(matches!(
        project.add_lock("Cargo.lock", b""),
        Err(Refused::DuplicatePath { .. })
    ));
    let mut outside = Workspace::new(Limits::default());
    assert!(matches!(
        outside.add_lock("../Cargo.lock", b""),
        Err(Refused::PathOutside { .. })
    ));
}
