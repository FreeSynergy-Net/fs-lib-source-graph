//! Pattern: Visitor – walk the module tree of a rustdoc JSON from its root and tie what it finds.
//!
//! Every id is resolved through the file's own maps; an id the file does not hold is counted and the read is refused
//! (never a panic, never a guess). A source path that is not plain and relative is dropped and named, never opened. This
//! module reads bytes only.

mod raw;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::item::{Dropped, EdgeKind, ItemEdge, ItemGraph, ItemKind, ItemNode};
use crate::limits::{Limits, Refused};
use crate::text::{clean, is_crate_name, is_plain_relative};
use raw::{Doc, Head, Item, Visibility};

/// Read the rustdoc JSON of one crate.
///
/// `formats` is the list of `format_version` numbers this reader may take (data: the module hands it in from its settings).
///
/// # Errors
/// [`Refused`]: the file is over `rustdoc_bytes`, is not rustdoc JSON, has a version outside `formats`, has more items than
/// `items`, nests modules deeper than `depth`, or holds references to ids it does not define.
pub fn read_rustdoc(bytes: &[u8], formats: &[u32], limits: &Limits) -> Result<ItemGraph, Refused> {
    if bytes.len() > limits.rustdoc_bytes {
        return Err(Refused::InputTooLarge {
            path: "rustdoc.json".into(),
            size: bytes.len(),
            limit: limits.rustdoc_bytes,
        });
    }
    let not = |e: serde_json::Error| Refused::NotRustdoc {
        reason: clean(&e.to_string(), limits.text_bytes),
    };
    let head: Head = serde_json::from_slice(bytes).map_err(not)?;
    if !formats.contains(&head.format_version) {
        return Err(Refused::UnsupportedFormat {
            found: head.format_version,
        });
    }
    let doc: Doc = serde_json::from_slice(bytes).map_err(not)?;
    if doc.index.len() > limits.items {
        return Err(Refused::TooMany {
            what: "items",
            limit: limits.items,
        });
    }
    Reader::new(&doc, limits)?.read()
}

struct Reader<'a> {
    doc: &'a Doc,
    limits: &'a Limits,
    index: HashMap<u32, &'a Item>,
    /// Local items by id: the path the walk gave them.
    local: HashMap<u32, String>,
    unknown: usize,
    out: ItemGraph,
}

fn id_of(key: &str) -> Result<u32, Refused> {
    key.parse().map_err(|_| Refused::NotRustdoc {
        reason: "an item key is not a number".into(),
    })
}

impl<'a> Reader<'a> {
    fn new(doc: &'a Doc, limits: &'a Limits) -> Result<Self, Refused> {
        let mut index = HashMap::new();
        for (key, item) in &doc.index {
            index.insert(id_of(key)?, item);
        }
        Ok(Self {
            doc,
            limits,
            index,
            local: HashMap::new(),
            unknown: 0,
            out: ItemGraph::default(),
        })
    }

    fn read(mut self) -> Result<ItemGraph, Refused> {
        let root = self
            .index
            .get(&self.doc.root)
            .copied()
            .filter(|r| r.inner.module.is_some());
        let Some(root) = root else {
            return Err(Refused::NotRustdoc {
                reason: "the root is not a module".into(),
            });
        };
        let name = root.name.clone().unwrap_or_default();
        if !is_crate_name(&name) {
            return Err(Refused::BadName {
                path: "rustdoc.json".into(),
            });
        }
        self.out.crate_name.clone_from(&name);
        self.walk(self.doc.root, name)?;
        self.ties();
        if self.unknown > 0 {
            return Err(Refused::UnknownIds {
                count: self.unknown,
            });
        }
        self.out.items.sort_by(|a, b| a.path.cmp(&b.path));
        self.out.edges.sort();
        self.out.edges.dedup();
        Ok(self.out)
    }

    /// The module tree from `root`, one stack, no recursion: a depth limit and a visited set end any loop.
    fn walk(&mut self, root: u32, name: String) -> Result<(), Refused> {
        let mut stack = vec![(root, name, 0usize)];
        let mut seen = BTreeSet::new();
        while let Some((id, path, depth)) = stack.pop() {
            if !seen.insert(id) {
                continue;
            }
            if depth > self.limits.depth {
                return Err(Refused::TooMany {
                    what: "module depth",
                    limit: self.limits.depth,
                });
            }
            let Some(item) = self.index.get(&id).copied() else {
                self.unknown += 1;
                continue;
            };
            let Some(kind) = kind_of(item) else { continue };
            self.local.insert(id, path.clone());
            self.add(&path, kind, item);
            let Some(module) = &item.inner.module else {
                continue;
            };
            for child_id in &module.items {
                let Some(child) = self.index.get(child_id).copied() else {
                    self.unknown += 1;
                    continue;
                };
                let (Some(name), Some(_)) = (&child.name, kind_of(child)) else {
                    continue;
                };
                let child_path = format!("{path}::{}", clean(name, self.limits.text_bytes));
                self.out.edges.push(ItemEdge {
                    from: path.clone(),
                    to: child_path.clone(),
                    kind: EdgeKind::Contains,
                    file: None,
                    line: None,
                });
                stack.push((*child_id, child_path, depth + 1));
            }
        }
        Ok(())
    }

    fn add(&mut self, path: &str, kind: ItemKind, item: &Item) {
        let (file, line) = self.place(item);
        let visibility = match &item.visibility {
            Some(Visibility::Word(w)) => clean(w, 16),
            Some(Visibility::Other(_)) => "restricted".to_owned(),
            None => "default".to_owned(),
        };
        let doc = item
            .docs
            .as_deref()
            .and_then(|d| d.lines().next())
            .map(|l| clean(l, self.limits.text_bytes))
            .unwrap_or_default();
        self.out.items.push(ItemNode {
            path: path.to_owned(),
            kind,
            visibility,
            doc,
            file,
            line,
        });
    }

    /// The source place of an item; a path that is not plain and relative is dropped and named, never kept.
    fn place(&mut self, item: &Item) -> (Option<String>, Option<u32>) {
        let Some(span) = &item.span else {
            return (None, None);
        };
        if span.filename.len() <= self.limits.path_bytes && is_plain_relative(&span.filename) {
            (Some(span.filename.clone()), Some(span.begin.0))
        } else {
            let name = clean(&span.filename, self.limits.text_bytes);
            self.out.dropped.push(Dropped {
                what: "span path",
                name,
            });
            (None, None)
        }
    }

    /// The path of an id: a local item by the walk, an item of another crate by the file's `paths`.
    fn path_of(&self, id: u32) -> Option<String> {
        if let Some(local) = self.local.get(&id) {
            return Some(local.clone());
        }
        let summary = self.doc.paths.get(&id.to_string())?;
        let joined = summary
            .path
            .iter()
            .map(|s| clean(s, self.limits.text_bytes))
            .collect::<Vec<_>>()
            .join("::");
        Some(joined)
    }

    /// `implements` and `supertrait` ties; run after the walk, so every local path is known.
    fn ties(&mut self) {
        let ordered: BTreeMap<u32, &Item> = self.index.iter().map(|(k, v)| (*k, *v)).collect();
        for (id, item) in ordered {
            if let Some(tr) = &item.inner.tr
                && let Some(from) = self.local.get(&id).cloned()
            {
                for bound in &tr.bounds {
                    let Some(bound) = &bound.trait_bound else {
                        continue;
                    };
                    match self.path_of(bound.target.id) {
                        Some(to) => self.out.edges.push(ItemEdge {
                            from: from.clone(),
                            to,
                            kind: EdgeKind::Supertrait,
                            file: None,
                            line: None,
                        }),
                        None => self.unknown += 1,
                    }
                }
            }
            let Some(imp) = &item.inner.implementation else {
                continue;
            };
            let (Some(tr), Some(target)) = (&imp.tr, &imp.target.resolved_path) else {
                continue;
            };
            if imp.is_synthetic || imp.blanket.is_some() || item.crate_id != 0 {
                continue;
            }
            let (from, to) = (self.path_of(target.id), self.path_of(tr.id));
            let (Some(from), Some(to)) = (from, to) else {
                self.unknown += 1;
                continue;
            };
            let (file, line) = self.place(item);
            self.out.edges.push(ItemEdge {
                from,
                to,
                kind: EdgeKind::Implements,
                file,
                line,
            });
        }
    }
}

fn kind_of(item: &Item) -> Option<ItemKind> {
    let inner = &item.inner;
    if item.crate_id != 0 {
        return None;
    }
    if inner.module.is_some() {
        Some(ItemKind::Module)
    } else if inner.structure.is_some() {
        Some(ItemKind::Struct)
    } else if inner.enumeration.is_some() {
        Some(ItemKind::Enum)
    } else if inner.union.is_some() {
        Some(ItemKind::Union)
    } else if inner.type_alias.is_some() {
        Some(ItemKind::Alias)
    } else if inner.tr.is_some() {
        Some(ItemKind::Trait)
    } else {
        None
    }
}
