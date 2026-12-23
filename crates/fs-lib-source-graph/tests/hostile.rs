//! Pattern: Specification – a project that is not to be trusted: every row is a refusal or a cleaned text, never a panic.

use fs_lib_source_graph::{Limits, Refused, Workspace};

fn add(text: &[u8]) -> Result<(), Refused> {
    Workspace::new(Limits::default()).add("Cargo.toml", text)
}

#[test]
fn a_manifest_over_the_limit_is_refused_with_the_size_and_the_limit() {
    let limits = Limits {
        input_bytes: 10,
        ..Limits::default()
    };
    let refused = Workspace::new(limits).add("Cargo.toml", &[b' '; 11]);
    assert_eq!(
        refused,
        Err(Refused::InputTooLarge {
            path: "Cargo.toml".into(),
            size: 11,
            limit: 10
        })
    );
}

#[test]
fn bytes_that_are_not_a_manifest_are_refused() {
    for bytes in [&b"\xff\xfe"[..], b"[package", b"name = ", b"[[a]]\n[a]"] {
        assert!(
            matches!(add(bytes), Err(Refused::NotAManifest { .. })),
            "{bytes:?}"
        );
    }
}

#[test]
fn deep_nesting_is_a_refusal_and_not_a_stack_overflow() {
    let deep = format!("a = {}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert!(matches!(
        add(deep.as_bytes()),
        Err(Refused::NotAManifest { .. })
    ));
}

#[test]
fn names_that_are_not_crate_names_are_refused() {
    for text in [
        "[package]\nname = \"a b\"\n",
        "[package]\nname = \"\"\n",
        "[package]\nname = \"a/../b\"\n",
        "[package]\nname = \"ok\"\n[dependencies]\n\"x\\u0000y\" = \"1\"\n",
        "[package]\nname = \"ok\"\n[dependencies]\nx = { package = \"p q\", version = \"1\" }\n",
    ] {
        assert!(
            matches!(add(text.as_bytes()), Err(Refused::BadName { .. })),
            "{text}"
        );
    }
    let long = format!("[package]\nname = \"{}\"\n", "a".repeat(65));
    assert!(matches!(add(long.as_bytes()), Err(Refused::BadName { .. })));
}

#[test]
fn a_dependency_that_is_neither_text_nor_table_is_refused() {
    let refused = add(b"[package]\nname = \"ok\"\n[dependencies]\nx = 5\n");
    assert!(matches!(refused, Err(Refused::NotAManifest { .. })));
}

#[test]
fn a_path_that_leaves_the_project_or_has_dots_is_never_taken() {
    for path in [
        "../Cargo.toml",
        "/etc/Cargo.toml",
        "a/./Cargo.toml",
        "a//Cargo.toml",
        "a\\b\\Cargo.toml",
        "",
        "a/\u{202e}b/Cargo.toml",
    ] {
        let refused = Workspace::new(Limits::default()).add(path, b"[package]\nname = \"ok\"\n");
        assert!(
            matches!(refused, Err(Refused::PathOutside { .. })),
            "{path:?}"
        );
    }
}

#[test]
fn a_dependency_path_that_climbs_out_never_names_a_member() {
    let mut project = Workspace::new(Limits::default());
    project
        .add("Cargo.toml", b"[package]\nname = \"top\"\n")
        .expect("top");
    let sub = "[package]\nname = \"sub\"\n[dependencies]\naway = { path = \"../../..\" }\nback = { path = \"..\" }\n";
    project.add("sub/Cargo.toml", sub.as_bytes()).expect("sub");
    let graph = project.graph().expect("graph");
    let away = graph
        .edges
        .iter()
        .find(|e| e.to == "away")
        .expect("a path out of the project stays a plain name");
    assert_eq!(away.rename, None);
    assert!(graph.crates.iter().any(|c| c.name == "away" && !c.member));
    let back = graph
        .edges
        .iter()
        .find(|e| e.to == "top")
        .expect("`..` from sub is the project root: the member there");
    assert_eq!(back.rename.as_deref(), Some("back"));
}

#[test]
fn the_limits_on_manifests_edges_and_features_are_named() {
    let mut few = Workspace::new(Limits {
        crates: 1,
        ..Limits::default()
    });
    few.add("a/Cargo.toml", b"[package]\nname = \"a\"\n")
        .expect("one");
    assert_eq!(
        few.add("b/Cargo.toml", b"[package]\nname = \"b\"\n"),
        Err(Refused::TooMany {
            what: "manifests",
            limit: 1
        })
    );

    let lines = "[package]\nname = \"a\"\n[dependencies]\nx = \"1\"\ny = \"1\"\n";
    let mut narrow = Workspace::new(Limits {
        edges: 1,
        ..Limits::default()
    });
    assert_eq!(
        narrow.add("Cargo.toml", lines.as_bytes()),
        Err(Refused::TooMany {
            what: "dependency lines",
            limit: 1
        })
    );

    let mut across = Workspace::new(Limits {
        edges: 1,
        ..Limits::default()
    });
    across
        .add(
            "a/Cargo.toml",
            b"[package]\nname = \"a\"\n[dependencies]\nx = \"1\"\n",
        )
        .expect("one line");
    let second = across.add(
        "b/Cargo.toml",
        b"[package]\nname = \"b\"\n[dependencies]\nx = \"1\"\n",
    );
    assert_eq!(
        second,
        Err(Refused::TooMany {
            what: "dependency lines",
            limit: 1
        }),
        "the total counts, not each manifest"
    );

    let mut heavy = Workspace::new(Limits {
        project_bytes: 40,
        ..Limits::default()
    });
    heavy
        .add("a/Cargo.toml", b"[package]\nname = \"a\"\n")
        .expect("small");
    let more = heavy.add(
        "b/Cargo.toml",
        b"[package]\nname = \"b\"\nversion = \"1.0.0\"\n",
    );
    assert_eq!(
        more,
        Err(Refused::TooMany {
            what: "manifest bytes",
            limit: 40
        }),
        "the bytes of all manifests together"
    );

    let mut wide = Workspace::new(Limits {
        path_bytes: 10,
        ..Limits::default()
    });
    let long = wide.add("aaaaaaaaaaaa/Cargo.toml", b"[package]\nname = \"a\"\n");
    assert_eq!(
        long,
        Err(Refused::TooMany {
            what: "path bytes",
            limit: 10
        })
    );

    let features = "[package]\nname = \"a\"\n[features]\nf1 = []\nf2 = []\n";
    let mut crowded = Workspace::new(Limits {
        features: 1,
        ..Limits::default()
    });
    assert_eq!(
        crowded.add("Cargo.toml", features.as_bytes()),
        Err(Refused::TooMany {
            what: "features",
            limit: 1
        })
    );
}

#[test]
fn two_manifests_with_one_package_name_are_refused() {
    let mut project = Workspace::new(Limits::default());
    project
        .add("a/Cargo.toml", b"[package]\nname = \"same\"\n")
        .expect("first");
    assert_eq!(
        project.add("b/Cargo.toml", b"[package]\nname = \"same\"\n"),
        Err(Refused::Duplicate {
            name: "same".into()
        })
    );
}

#[test]
fn texts_lose_control_and_direction_characters_and_are_cut_at_the_limit() {
    let text =
        "[package]\nname = \"ok\"\nversion = \"1.\\u202e0\\u0007.\\u200b0\"\nedition = \"2024\"\n";
    let mut project = Workspace::new(Limits::default());
    project
        .add("Cargo.toml", text.as_bytes())
        .expect("manifest");
    assert_eq!(
        project.graph().expect("graph").crates[0].version.as_deref(),
        Some("1.0.0")
    );

    let long = format!(
        "[package]\nname = \"ok\"\nversion = \"{}\"\n",
        "9".repeat(300)
    );
    let mut project = Workspace::new(Limits {
        text_bytes: 8,
        ..Limits::default()
    });
    project
        .add("Cargo.toml", long.as_bytes())
        .expect("manifest");
    assert_eq!(
        project.graph().expect("graph").crates[0].version.as_deref(),
        Some("99999999\u{2026}")
    );
}

#[test]
fn a_second_manifest_at_the_same_path_is_refused_not_merged() {
    let mut project = Workspace::new(Limits::default());
    project
        .add("a/Cargo.toml", b"[package]\nname = \"one\"\n")
        .expect("first");
    let refused = project.add("a/Cargo.toml", b"[package]\nname = \"two\"\n");
    assert_eq!(
        refused,
        Err(Refused::DuplicatePath {
            path: "a/Cargo.toml".into()
        })
    );
    let virtual_twice = project.add("a/Cargo.toml", b"[workspace]\n");
    assert!(matches!(virtual_twice, Err(Refused::DuplicatePath { .. })));
}
