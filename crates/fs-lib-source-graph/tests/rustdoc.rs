//! Pattern: Specification – the items of a crate from its rustdoc JSON: a real file, then files that lie.

use fs_lib_source_graph::{EdgeKind, ItemGraph, ItemKind, Limits, Refused, read_rustdoc};

const SAMPLE: &[u8] = include_bytes!("data/sample-61.json");
const FORMATS: &[u32] = &[61];

fn read(bytes: &[u8]) -> Result<ItemGraph, Refused> {
    read_rustdoc(bytes, FORMATS, &Limits::default())
}

/// A rustdoc file from parts: `items` are the entries of `index` (without braces), `paths` the entries of `paths`.
fn file(items: &str, paths: &str) -> String {
    format!(r#"{{"root":0,"format_version":61,"index":{{{items}}},"paths":{{{paths}}}}}"#)
}

const ROOT: &str = r#""0":{"name":"demo","crate_id":0,"visibility":"public","span":null,"docs":"Root.","inner":{"module":{"is_crate":true,"items":[1]}}}"#;
const TYPE: &str = r#""1":{"name":"S","crate_id":0,"visibility":"public","span":{"filename":"src/lib.rs","begin":[3,1]},"docs":"A type.\nMore.","inner":{"struct":{}}}"#;

#[test]
fn a_real_file_gives_modules_types_traits_and_the_two_kinds_of_tie() {
    let graph = read(SAMPLE).expect("the sample");
    assert_eq!(graph.crate_name, "sample");
    let paths: Vec<_> = graph
        .items
        .iter()
        .map(|i| (i.path.as_str(), i.kind))
        .collect();
    assert_eq!(
        paths,
        [
            ("sample", ItemKind::Module),
            ("sample::a", ItemKind::Module),
            ("sample::a::E", ItemKind::Enum),
            ("sample::a::S", ItemKind::Struct),
            ("sample::a::Super", ItemKind::Trait),
            ("sample::a::T", ItemKind::Trait),
        ]
    );
    let tie = |from: &str, to: &str, kind| {
        graph
            .edges
            .iter()
            .any(|e| e.from == from && e.to == to && e.kind == kind)
    };
    assert!(tie("sample", "sample::a", EdgeKind::Contains));
    assert!(tie("sample::a", "sample::a::S", EdgeKind::Contains));
    assert!(tie("sample::a::S", "sample::a::T", EdgeKind::Implements));
    assert!(tie(
        "sample::a::S",
        "sample::a::Super",
        EdgeKind::Implements
    ));
    assert!(tie(
        "sample::a::T",
        "sample::a::Super",
        EdgeKind::Supertrait
    ));
    let implements: Vec<_> = graph
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::Implements)
        .collect();
    assert_eq!(
        implements.len(),
        2,
        "no synthetic (Send, Sync) and no blanket impl, no inherent impl"
    );
    assert!(
        implements
            .iter()
            .all(|e| e.file.as_deref() == Some("src/lib.rs") && e.line == Some(2))
    );
    assert_eq!(graph.dropped, []);
}

#[test]
fn a_small_file_gives_the_first_doc_line_the_place_and_the_visibility() {
    let graph = read(file(&format!("{ROOT},{TYPE}"), "").as_bytes()).expect("graph");
    let s = graph.items.iter().find(|i| i.path == "demo::S").expect("S");
    assert_eq!(
        (s.doc.as_str(), s.visibility.as_str()),
        ("A type.", "public")
    );
    assert_eq!((s.file.as_deref(), s.line), (Some("src/lib.rs"), Some(3)));
}

#[test]
fn a_version_outside_the_list_is_refused_with_the_number() {
    let lone = file(&ROOT.replace("[1]", "[]"), "");
    assert_eq!(
        read(lone.replace("61", "999").as_bytes()),
        Err(Refused::UnsupportedFormat { found: 999 })
    );
    assert!(read_rustdoc(lone.as_bytes(), &[60, 61], &Limits::default()).is_ok());
    assert_eq!(
        read_rustdoc(lone.as_bytes(), &[], &Limits::default()),
        Err(Refused::UnsupportedFormat { found: 61 })
    );
}

#[test]
fn an_id_the_file_does_not_hold_is_counted_and_refused_never_a_panic() {
    let missing_child = ROOT.replace("[1]", "[1,7,8]");
    let refused = read(file(&format!("{missing_child},{TYPE}"), "").as_bytes());
    assert_eq!(refused, Err(Refused::UnknownIds { count: 2 }));

    let imp = r#""2":{"name":null,"crate_id":0,"span":null,"inner":{"impl":{"trait":{"id":99},"for":{"resolved_path":{"id":1}},"is_synthetic":false,"blanket_impl":null}}}"#;
    let refused = read(file(&format!("{ROOT},{TYPE},{imp}"), "").as_bytes());
    assert_eq!(
        refused,
        Err(Refused::UnknownIds { count: 1 }),
        "a trait id that neither index nor paths know"
    );
    let known = read(
        file(
            &format!("{ROOT},{TYPE},{imp}"),
            r#""99":{"path":["other","Trait"]}"#,
        )
        .as_bytes(),
    )
    .expect("known by paths");
    assert!(
        known
            .edges
            .iter()
            .any(|e| e.to == "other::Trait" && e.kind == EdgeKind::Implements)
    );

    let supers = r#""3":{"name":"T","crate_id":0,"inner":{"trait":{"bounds":[{"trait_bound":{"trait":{"id":404}}}]}}}"#;
    let linked = ROOT.replace("[1]", "[1,3]");
    let refused = read(file(&format!("{linked},{TYPE},{supers}"), "").as_bytes());
    assert_eq!(refused, Err(Refused::UnknownIds { count: 1 }));
}

#[test]
fn a_source_path_that_is_not_plain_and_relative_is_dropped_and_named() {
    for bad in [
        "/etc/passwd",
        "../x.rs",
        "a/../b.rs",
        "C:\\\\x.rs",
        "src/\\u202elib.rs",
    ] {
        let item = TYPE.replace("src/lib.rs", bad);
        let graph = read(file(&format!("{ROOT},{item}"), "").as_bytes()).expect("graph");
        let s = graph.items.iter().find(|i| i.path == "demo::S").expect("S");
        assert_eq!((s.file.as_deref(), s.line), (None, None), "{bad}");
        assert_eq!(graph.dropped.len(), 1, "{bad}");
        assert!(!graph.dropped[0].name.contains('\u{202e}'));
    }
}

#[test]
fn doc_lines_and_names_lose_control_and_direction_characters() {
    let item = TYPE.replace("A type.\\nMore.", "Evil \\u202e\\u0007text\\u200b ok");
    let graph = read(file(&format!("{ROOT},{item}"), "").as_bytes()).expect("graph");
    let s = graph.items.iter().find(|i| i.path == "demo::S").expect("S");
    assert_eq!(s.doc, "Evil text ok");
    let long = TYPE.replace("A type.\\nMore.", &"x".repeat(1000));
    let graph = read(file(&format!("{ROOT},{long}"), "").as_bytes()).expect("graph");
    assert!(
        graph
            .items
            .iter()
            .find(|i| i.path == "demo::S")
            .expect("S")
            .doc
            .len()
            <= 256 + 3
    );
}

#[test]
fn files_that_are_not_rustdoc_or_lie_about_their_shape_are_refused() {
    for bytes in [
        &b"{"[..],
        b"[]",
        b"null",
        b"\xff",
        br#"{"format_version":61}"#,
        br#"{"format_version":"61","root":0,"index":{}}"#,
    ] {
        assert!(read(bytes).is_err(), "{bytes:?}");
    }
    let not_a_module = file(TYPE, "").replace("\"root\":0", "\"root\":1");
    assert!(matches!(
        read(not_a_module.as_bytes()),
        Err(Refused::NotRustdoc { .. })
    ));
    let bad_key = file(&ROOT.replace("\"0\"", "\"zero\""), "");
    assert!(matches!(
        read(bad_key.as_bytes()),
        Err(Refused::NotRustdoc { .. })
    ));
    let bad_root_name = file(&ROOT.replace("demo", "a b"), "");
    assert!(matches!(
        read(bad_root_name.as_bytes()),
        Err(Refused::BadName { .. })
    ));
}

#[test]
fn deep_json_and_a_module_loop_end_in_a_refusal() {
    let deep = format!(
        r#"{{"format_version":61,"root":0,"index":{}{}}}"#,
        "[".repeat(100_000),
        "]".repeat(100_000)
    );
    assert!(matches!(
        read(deep.as_bytes()),
        Err(Refused::NotRustdoc { .. })
    ));

    let looping = ROOT.replace("[1]", "[0]");
    let graph =
        read(file(&looping, "").as_bytes()).expect("a module that holds itself is walked once");
    assert_eq!(graph.items.len(), 1);

    let mut items = vec![ROOT.to_owned()];
    for n in 1..40 {
        items.push(format!(
            r#""{n}":{{"name":"m","crate_id":0,"inner":{{"module":{{"items":[{}]}}}}}}"#,
            n + 1
        ));
    }
    items.push(r#""40":{"name":"m","crate_id":0,"inner":{"module":{"items":[]}}}"#.to_owned());
    let limits = Limits {
        depth: 10,
        ..Limits::default()
    };
    let refused = read_rustdoc(file(&items.join(","), "").as_bytes(), FORMATS, &limits);
    assert_eq!(
        refused,
        Err(Refused::TooMany {
            what: "module depth",
            limit: 10
        })
    );
}

#[test]
fn the_size_and_item_limits_are_named() {
    let small = Limits {
        rustdoc_bytes: 10,
        ..Limits::default()
    };
    let refused = read_rustdoc(SAMPLE, FORMATS, &small);
    assert!(matches!(
        refused,
        Err(Refused::InputTooLarge { limit: 10, .. })
    ));
    let few = Limits {
        items: 3,
        ..Limits::default()
    };
    assert_eq!(
        read_rustdoc(SAMPLE, FORMATS, &few),
        Err(Refused::TooMany {
            what: "items",
            limit: 3
        })
    );
}

#[test]
fn items_of_other_crates_are_never_listed_as_ours() {
    let foreign = TYPE.replace("\"crate_id\":0", "\"crate_id\":7");
    let graph = read(file(&format!("{ROOT},{foreign}"), "").as_bytes()).expect("graph");
    assert_eq!(
        graph.items.len(),
        1,
        "only the root: a foreign item in our module list is skipped"
    );
}

#[test]
fn an_id_has_one_spelling_and_one_definition() {
    for key in ["01", "+1", "1.0", " 1", "0x1", "4294967296", "-1"] {
        let item = TYPE.replace("\"1\"", &format!("\"{key}\""));
        let refused = read(file(&format!("{ROOT},{item}"), "").as_bytes());
        assert!(matches!(refused, Err(Refused::NotRustdoc { .. })), "{key}");
    }
    let twice = read(file(&format!("{ROOT},{TYPE},{TYPE}"), "").as_bytes());
    assert!(
        matches!(twice, Err(Refused::NotRustdoc { .. })),
        "a repeated key is refused, not merged"
    );
    let paths = read(
        file(
            &format!("{ROOT},{TYPE}"),
            r#""9":{"path":["a"]},"9":{"path":["b"]}"#,
        )
        .as_bytes(),
    );
    assert!(matches!(paths, Err(Refused::NotRustdoc { .. })));
    let noncanonical = read(file(&format!("{ROOT},{TYPE}"), r#""09":{"path":["a"]}"#).as_bytes());
    assert!(matches!(noncanonical, Err(Refused::NotRustdoc { .. })));
}

#[test]
fn a_module_that_lists_one_child_many_times_costs_one_tie() {
    let many = format!("[{}]", vec!["1"; 100_000].join(","));
    let root = ROOT.replace("[1]", &many);
    let graph = read(file(&format!("{root},{TYPE}"), "").as_bytes()).expect("graph");
    assert_eq!(graph.edges.len(), 1);
    assert_eq!(graph.items.len(), 2);
}

#[test]
fn ties_and_paths_are_counted_as_they_are_made() {
    let second = TYPE.replace("\"1\"", "\"2\"").replace("\"S\"", "\"R\"");
    let root = ROOT.replace("[1]", "[1,2]");
    let text = file(&format!("{root},{TYPE},{second}"), "");
    let few = Limits {
        edges: 1,
        ..Limits::default()
    };
    assert_eq!(
        read_rustdoc(text.as_bytes(), FORMATS, &few),
        Err(Refused::TooMany {
            what: "ties",
            limit: 1
        })
    );

    let long = TYPE.replace("\"S\"", &format!("\"{}\"", "n".repeat(60)));
    let narrow = Limits {
        path_bytes: 20,
        ..Limits::default()
    };
    let refused = read_rustdoc(
        file(&format!("{ROOT},{long}"), "").as_bytes(),
        FORMATS,
        &narrow,
    );
    assert_eq!(
        refused,
        Err(Refused::TooMany {
            what: "item path bytes",
            limit: 20
        })
    );

    let external = r#""99":{"path":["other","Trait"]}"#.replace("Trait", &"T".repeat(60));
    let imp = r#""2":{"name":null,"crate_id":0,"inner":{"impl":{"trait":{"id":99},"for":{"resolved_path":{"id":1}},"is_synthetic":false,"blanket_impl":null}}}"#;
    let refused = read_rustdoc(
        file(&format!("{ROOT},{TYPE},{imp}"), &external).as_bytes(),
        FORMATS,
        &narrow,
    );
    assert_eq!(
        refused,
        Err(Refused::TooMany {
            what: "item path bytes",
            limit: 20
        }),
        "an outside path is bounded too"
    );
}

#[test]
fn a_name_that_is_not_an_identifier_never_becomes_a_path_segment() {
    for bad in ["a::b", "", "a b", "1x", "x-y", "a\\u202eb", "::", "r#"] {
        let item = TYPE.replace("\"S\"", &format!("\"{bad}\""));
        let graph = read(file(&format!("{ROOT},{item}"), "").as_bytes()).expect("graph");
        assert_eq!(graph.items.len(), 1, "{bad:?}: only the root is listed");
        assert_eq!(graph.dropped.len(), 1, "{bad:?}");
        assert_eq!(graph.dropped[0].what, "item name");
        assert!(graph.edges.is_empty(), "{bad:?}");
    }
    for good in ["r#type", "_x", "Straße", "snake_case_1"] {
        let item = TYPE.replace("\"S\"", &format!("\"{good}\""));
        let graph = read(file(&format!("{ROOT},{item}"), "").as_bytes()).expect("graph");
        assert_eq!(graph.items.len(), 2, "{good}");
    }
}
