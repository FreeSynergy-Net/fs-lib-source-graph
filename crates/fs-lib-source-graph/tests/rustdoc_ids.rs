//! Pattern: Specification – ids, ties and names of a rustdoc file that lies.

use fs_lib_source_graph::{ItemGraph, Limits, Refused, read_rustdoc};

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

#[test]
fn a_path_of_another_crate_with_a_segment_that_is_no_identifier_is_dropped_and_named() {
    let imp = r#""2":{"name":null,"crate_id":0,"inner":{"impl":{"trait":{"id":99},"for":{"resolved_path":{"id":1}},"is_synthetic":false,"blanket_impl":null}}}"#;
    for bad in [
        r#"["other","a::b"]"#,
        r#"["other",""]"#,
        r#"["other","x y"]"#,
        r#"["other","\u202e"]"#,
        "[]",
    ] {
        let paths = format!(r#""99":{{"path":{bad}}}"#);
        let graph = read(file(&format!("{ROOT},{TYPE},{imp}"), &paths).as_bytes()).expect("graph");
        assert!(
            graph
                .edges
                .iter()
                .all(|e| e.kind != fs_lib_source_graph::EdgeKind::Implements),
            "{bad}"
        );
        assert_eq!(graph.dropped.len(), 1, "{bad}");
        assert_eq!(graph.dropped[0].what, "outside path");
        assert!(!graph.dropped[0].name.contains('\u{202e}'), "{bad}");
    }
    let good = read(
        file(
            &format!("{ROOT},{TYPE},{imp}"),
            r#""99":{"path":["other","Trait"]}"#,
        )
        .as_bytes(),
    )
    .expect("graph");
    assert_eq!(good.dropped, []);
}

#[test]
fn the_dropped_list_is_bounded_and_says_how_many_more() {
    let mut items = vec![ROOT.replace(
        "[1]",
        &format!(
                "[{}]",
                (1..=50)
                    .map(|n| n.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            ),
    )];
    for n in 1..=50 {
        items.push(format!(
            r#""{n}":{{"name":"a::b{n}","crate_id":0,"inner":{{"struct":{{}}}}}}"#
        ));
    }
    let limits = Limits {
        dropped: 10,
        ..Limits::default()
    };
    let graph =
        fs_lib_source_graph::read_rustdoc(file(&items.join(","), "").as_bytes(), FORMATS, &limits)
            .expect("graph");
    assert_eq!(graph.dropped.len(), 11, "ten kept and one last entry");
    assert_eq!(
        (graph.dropped[10].what, graph.dropped[10].name.as_str()),
        ("not listed", "40 more")
    );
    let all = read(file(&items.join(","), "").as_bytes()).expect("graph");
    assert_eq!(
        all.dropped.len(),
        50,
        "under the default limit nothing is cut"
    );
}
