//! Pattern: Parser – one `Cargo.toml` as the facts this crate needs; every text cleaned, every count limited.

use toml::{Table, Value};

use crate::graph::Class;
use crate::limits::{Limits, Refused};
use crate::text::{clean, is_crate_name};

/// What one dependency line says, before the workspace fills in what it inherits.
#[derive(Clone, Debug, Default)]
pub(crate) struct Spec {
    pub inherit: bool,
    pub version: Option<String>,
    pub path: Option<String>,
    pub git: bool,
    pub package: Option<String>,
    pub optional: bool,
}

pub(crate) struct Line {
    pub key: String,
    pub class: Class,
    pub target: Option<String>,
    pub spec: Spec,
}

/// The `[workspace]` table: the shared dependencies and package fields.
#[derive(Default)]
pub(crate) struct Root {
    pub deps: Vec<(String, Spec)>,
    pub version: Option<String>,
    pub edition: Option<String>,
}

pub(crate) struct Raw {
    pub path: String,
    pub name: Option<String>,
    pub version: Option<String>,
    pub edition: Option<String>,
    pub inherits_version: bool,
    pub inherits_edition: bool,
    pub kinds: Vec<String>,
    pub features: Vec<String>,
    pub lines: Vec<Line>,
    pub root: Option<Root>,
}

fn text(value: &Value, limits: &Limits) -> Option<String> {
    value.as_str().map(|s| clean(s, limits.text_bytes))
}

/// A field that is text or `{ workspace = true }`: (text, inherits).
fn inheritable(value: Option<&Value>, limits: &Limits) -> (Option<String>, bool) {
    match value {
        Some(Value::Table(t)) => (
            None,
            t.get("workspace").and_then(Value::as_bool) == Some(true),
        ),
        Some(v) => (text(v, limits), false),
        None => (None, false),
    }
}

fn spec(path: &str, key: &str, value: &Value, limits: &Limits) -> Result<Spec, Refused> {
    let bad = |reason: String| Refused::NotAManifest {
        path: path.to_owned(),
        reason,
    };
    match value {
        Value::String(v) => Ok(Spec {
            version: Some(clean(v, limits.text_bytes)),
            ..Spec::default()
        }),
        Value::Table(t) => {
            let package = match t.get("package").and_then(Value::as_str) {
                Some(p) if is_crate_name(p) => Some(p.to_owned()),
                Some(_) => {
                    return Err(Refused::BadName {
                        path: path.to_owned(),
                    });
                }
                None => None,
            };
            Ok(Spec {
                inherit: t.get("workspace").and_then(Value::as_bool) == Some(true),
                version: t.get("version").and_then(|v| text(v, limits)),
                path: t.get("path").and_then(Value::as_str).map(str::to_owned),
                git: t.contains_key("git"),
                package,
                optional: t.get("optional").and_then(Value::as_bool) == Some(true),
            })
        }
        _ => Err(bad(format!(
            "the dependency {} is neither text nor a table",
            clean(key, 64)
        ))),
    }
}

fn section(
    path: &str,
    table: Option<&Value>,
    (class, target): (Class, Option<&str>),
    limits: &Limits,
    out: &mut Vec<Line>,
) -> Result<(), Refused> {
    let Some(Value::Table(deps)) = table else {
        return Ok(());
    };
    for (key, value) in deps {
        if !is_crate_name(key) {
            return Err(Refused::BadName {
                path: path.to_owned(),
            });
        }
        if out.len() >= limits.edges {
            return Err(Refused::TooMany {
                what: "dependency lines",
                limit: limits.edges,
            });
        }
        let spec = spec(path, key, value, limits)?;
        out.push(Line {
            key: key.clone(),
            class,
            target: target.map(|t| clean(t, limits.text_bytes)),
            spec,
        });
    }
    Ok(())
}

fn kinds(doc: &Table) -> Vec<String> {
    let mut found = Vec::new();
    if let Some(Value::Table(lib)) = doc.get("lib") {
        let macro_lib = lib.get("proc-macro").and_then(Value::as_bool) == Some(true);
        found.push(if macro_lib { "proc-macro" } else { "lib" }.to_owned());
    }
    if matches!(doc.get("bin"), Some(Value::Array(a)) if !a.is_empty()) {
        found.push("bin".to_owned());
    }
    found
}

fn root(path: &str, workspace: &Table, limits: &Limits) -> Result<Root, Refused> {
    let mut deps = Vec::new();
    if let Some(Value::Table(table)) = workspace.get("dependencies") {
        for (key, value) in table {
            if !is_crate_name(key) {
                return Err(Refused::BadName {
                    path: path.to_owned(),
                });
            }
            if deps.len() >= limits.edges {
                return Err(Refused::TooMany {
                    what: "dependency lines",
                    limit: limits.edges,
                });
            }
            deps.push((key.clone(), spec(path, key, value, limits)?));
        }
    }
    let package = workspace.get("package").and_then(Value::as_table);
    Ok(Root {
        deps,
        version: package
            .and_then(|p| p.get("version"))
            .and_then(|v| text(v, limits)),
        edition: package
            .and_then(|p| p.get("edition"))
            .and_then(|v| text(v, limits)),
    })
}

pub(crate) fn parse(path: &str, bytes: &[u8], limits: &Limits) -> Result<Raw, Refused> {
    if bytes.len() > limits.input_bytes {
        return Err(Refused::InputTooLarge {
            path: path.to_owned(),
            size: bytes.len(),
            limit: limits.input_bytes,
        });
    }
    let not = |reason: String| Refused::NotAManifest {
        path: path.to_owned(),
        reason: clean(&reason, limits.text_bytes),
    };
    let source = std::str::from_utf8(bytes).map_err(|_| not("not UTF-8".to_owned()))?;
    let doc: Table = source
        .parse()
        .map_err(|e: toml::de::Error| not(e.message().to_owned()))?;

    let package = doc.get("package").and_then(Value::as_table);
    let name = match package.and_then(|p| p.get("name")).and_then(Value::as_str) {
        Some(n) if is_crate_name(n) => Some(n.to_owned()),
        Some(_) => {
            return Err(Refused::BadName {
                path: path.to_owned(),
            });
        }
        None => None,
    };
    let (version, inherits_version) = inheritable(package.and_then(|p| p.get("version")), limits);
    let (edition, inherits_edition) = inheritable(package.and_then(|p| p.get("edition")), limits);

    let mut lines = Vec::new();
    for (key, class) in [
        ("dependencies", Class::Normal),
        ("dev-dependencies", Class::Dev),
        ("build-dependencies", Class::Build),
    ] {
        section(path, doc.get(key), (class, None), limits, &mut lines)?;
    }
    if let Some(Value::Table(targets)) = doc.get("target") {
        for (target, value) in targets {
            let Value::Table(t) = value else { continue };
            for (key, class) in [
                ("dependencies", Class::Normal),
                ("dev-dependencies", Class::Dev),
                ("build-dependencies", Class::Build),
            ] {
                section(path, t.get(key), (class, Some(target)), limits, &mut lines)?;
            }
        }
    }
    let features: Vec<String> = match doc.get("features") {
        Some(Value::Table(f)) => f.keys().map(|k| clean(k, limits.text_bytes)).collect(),
        _ => Vec::new(),
    };
    if features.len() > limits.features {
        return Err(Refused::TooMany {
            what: "features",
            limit: limits.features,
        });
    }
    let root = match doc.get("workspace") {
        Some(Value::Table(w)) => Some(root(path, w, limits)?),
        _ => None,
    };
    Ok(Raw {
        path: path.to_owned(),
        name,
        version,
        edition,
        inherits_version,
        inherits_edition,
        kinds: kinds(&doc),
        features,
        lines,
        root,
    })
}
