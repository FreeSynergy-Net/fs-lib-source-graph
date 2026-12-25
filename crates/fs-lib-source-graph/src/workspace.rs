//! Pattern: Builder – the manifests of a project are handed in one by one; `graph` joins them.

use std::collections::{BTreeMap, BTreeSet};

use crate::graph::{CrateGraph, CrateNode, DependsOn, Source};
use crate::limits::{Limits, Refused};
use crate::lock::{self, Locked};
use crate::manifest::{Line, Raw, Spec, parse};
use crate::text::is_plain_relative;

/// The manifests of one project, as bytes the caller read; nothing here opens a path.
pub struct Workspace {
    limits: Limits,
    raws: Vec<Raw>,
    locked: Locked,
    lock_taken: bool,
    /// Bytes and dependency lines taken in so far: the limits count the whole project, not one manifest.
    taken: (usize, usize),
}

fn dir_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(dir, _)| dir)
}

/// `base` + `relative`, lexically: no link is followed. `None` when the result leaves the project (more `..` than depth) or
/// when `relative` is a root or has a backslash.
fn join(base: &str, relative: &str) -> Option<String> {
    if relative.starts_with('/') || relative.contains('\\') {
        return None;
    }
    let mut parts: Vec<&str> = base.split('/').filter(|s| !s.is_empty()).collect();
    for segment in relative.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

impl Workspace {
    /// An empty project with these limits.
    #[must_use]
    pub const fn new(limits: Limits) -> Self {
        Self {
            limits,
            raws: Vec::new(),
            locked: Locked::new(),
            lock_taken: false,
            taken: (0, 0),
        }
    }

    /// Add the bytes of the manifest at `path` (relative to the project root, plain segments only).
    ///
    /// # Errors
    /// [`Refused`]: the path is not a plain relative one, the project has too many manifests, the bytes are too large or not a
    /// manifest, a name is not a crate name, or the package name is taken.
    pub fn add(&mut self, path: &str, bytes: &[u8]) -> Result<(), Refused> {
        if path.len() > self.limits.path_bytes {
            return Err(Refused::TooMany {
                what: "path bytes",
                limit: self.limits.path_bytes,
            });
        }
        if !is_plain_relative(path) {
            return Err(Refused::PathOutside {
                path: crate::text::clean(path, self.limits.text_bytes),
            });
        }
        if self.raws.len() >= self.limits.crates {
            return Err(Refused::TooMany {
                what: "manifests",
                limit: self.limits.crates,
            });
        }
        if self.raws.iter().any(|r| r.path == path) {
            return Err(Refused::DuplicatePath {
                path: path.to_owned(),
            });
        }
        if self.taken.0.saturating_add(bytes.len()) > self.limits.project_bytes {
            return Err(Refused::TooMany {
                what: "manifest bytes",
                limit: self.limits.project_bytes,
            });
        }
        let raw = parse(path, bytes, &self.limits)?;
        if self.taken.1.saturating_add(raw.lines.len()) > self.limits.edges {
            return Err(Refused::TooMany {
                what: "dependency lines",
                limit: self.limits.edges,
            });
        }
        if let Some(name) = &raw.name
            && self.raws.iter().any(|r| r.name.as_ref() == Some(name))
        {
            return Err(Refused::Duplicate { name: name.clone() });
        }
        self.taken = (self.taken.0 + bytes.len(), self.taken.1 + raw.lines.len());
        self.raws.push(raw);
        Ok(())
    }

    /// Add the bytes of the project's `Cargo.lock` (once; a second one replaces nothing and is refused). It only fills
    /// [`CrateNode::locked`]; it adds no crate and no edge, and its bytes count toward the project size.
    ///
    /// # Errors
    /// [`Refused`]: a lock file was already handed in, the project is over its byte limit, or the bytes are not a lock file.
    pub fn add_lock(&mut self, path: &str, bytes: &[u8]) -> Result<(), Refused> {
        if !is_plain_relative(path) {
            return Err(Refused::PathOutside {
                path: crate::text::clean(path, self.limits.text_bytes),
            });
        }
        if self.lock_taken {
            return Err(Refused::DuplicatePath {
                path: crate::text::clean(path, self.limits.text_bytes),
            });
        }
        if self.taken.0.saturating_add(bytes.len()) > self.limits.project_bytes {
            return Err(Refused::TooMany {
                what: "manifest bytes",
                limit: self.limits.project_bytes,
            });
        }
        self.locked = lock::parse(path, bytes, &self.limits)?;
        self.lock_taken = true;
        self.taken.0 += bytes.len();
        Ok(())
    }

    /// The crates and the declared dependencies.
    ///
    /// # Errors
    /// Never today (every limit is checked by `add`); kept as `Result` because the rustdoc reader will join more input.
    pub fn graph(&self) -> Result<CrateGraph, Refused> {
        let root = self
            .raws
            .iter()
            .filter(|r| r.root.is_some())
            .min_by_key(|r| (r.path.matches('/').count(), r.path.as_str()));
        let members: BTreeMap<&str, &str> = self
            .raws
            .iter()
            .filter_map(|r| r.name.as_deref().map(|n| (dir_of(&r.path), n)))
            .collect();

        let mut edges = Vec::new();
        for raw in &self.raws {
            let Some(from) = &raw.name else { continue };
            for line in &raw.lines {
                edges.push(edge(from, raw, line, root, &members));
            }
        }
        edges.sort_by(|a, b| {
            (&a.from, &a.to, a.class, &a.target, &a.rename)
                .cmp(&(&b.from, &b.to, b.class, &b.target, &b.rename))
        });

        let mut crates: Vec<CrateNode> = self.raws.iter().filter_map(|r| node(r, root)).collect();
        for c in &mut crates {
            c.locked = self.locked.get(&c.name).cloned().unwrap_or_default();
        }
        crates.sort_by(|a, b| a.name.cmp(&b.name));
        let known: BTreeSet<String> = crates.iter().map(|c| c.name.clone()).collect();
        let outside: BTreeSet<&String> = edges
            .iter()
            .map(|e| &e.to)
            .filter(|t| !known.contains(*t))
            .collect();
        crates.extend(outside.into_iter().map(|name| CrateNode {
            name: name.clone(),
            version: None,
            edition: None,
            kinds: Vec::new(),
            features: Vec::new(),
            locked: self.locked.get(name.as_str()).cloned().unwrap_or_default(),
            member: false,
            manifest: None,
        }));
        Ok(CrateGraph { crates, edges })
    }
}

fn node(raw: &Raw, root: Option<&Raw>) -> Option<CrateNode> {
    let shared = root.and_then(|r| r.root.as_ref());
    Some(CrateNode {
        name: raw.name.clone()?,
        version: raw.version.clone().or_else(|| {
            raw.inherits_version
                .then(|| shared.and_then(|s| s.version.clone()))
                .flatten()
        }),
        edition: raw.edition.clone().or_else(|| {
            raw.inherits_edition
                .then(|| shared.and_then(|s| s.edition.clone()))
                .flatten()
        }),
        kinds: raw.kinds.clone(),
        features: raw.features.clone(),
        locked: Vec::new(),
        member: true,
        manifest: Some(raw.path.clone()),
    })
}

fn edge(
    from: &str,
    raw: &Raw,
    line: &Line,
    root: Option<&Raw>,
    members: &BTreeMap<&str, &str>,
) -> DependsOn {
    let mut spec: Spec = line.spec.clone();
    let mut base = dir_of(&raw.path).to_owned();
    if spec.inherit
        && let Some(shared) = root.and_then(|r| r.root.as_ref().map(|s| (r, s)))
        && let Some((_, wide)) = shared.1.deps.iter().find(|(k, _)| *k == line.key)
    {
        // The shared line gives where it comes from; the member only decides `optional`.
        dir_of(&shared.0.path).clone_into(&mut base);
        spec = Spec {
            inherit: true,
            optional: spec.optional,
            ..wide.clone()
        };
    }
    let mut to = spec.package.clone().unwrap_or_else(|| line.key.clone());
    let source = if let Some(path) = &spec.path {
        // A path that names a member is that member (whatever the key says); one that leaves the project is an outside crate
        // by its package name. Nothing is opened.
        if let Some(name) = join(&base, path).and_then(|dir| members.get(dir.as_str()).copied()) {
            name.clone_into(&mut to);
        }
        Source::Path
    } else if spec.git {
        Source::Git
    } else {
        Source::Registry
    };
    DependsOn {
        from: from.to_owned(),
        rename: (to != line.key).then(|| line.key.clone()),
        to,
        class: line.class,
        optional: spec.optional,
        target: line.target.clone(),
        requirement: spec.version,
        source,
    }
}
