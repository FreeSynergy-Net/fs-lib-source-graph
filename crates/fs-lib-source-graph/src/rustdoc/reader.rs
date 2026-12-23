//! Pattern: Visitor – the walk over the module tree and the ties between what it finds.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::ids::{Found, by_id, is_identifier, kind_of};
use super::raw::{Doc, Item, Summary, Visibility};
use crate::item::{Dropped, EdgeKind, ItemEdge, ItemGraph, ItemKind, ItemNode};
use crate::limits::{Limits, Refused};
use crate::text::{clean, is_crate_name, is_plain_relative};

pub(super) struct Reader<'a> {
    doc: &'a Doc,
    limits: &'a Limits,
    index: HashMap<u32, &'a Item>,
    /// Items of other crates, by id: only their path is known.
    summaries: HashMap<u32, &'a Summary>,
    /// Local items by id: the path the walk gave them.
    local: HashMap<u32, String>,
    unknown: usize,
    /// Entries that did not fit into `dropped` (see `Limits::dropped`).
    unlisted: usize,
    out: ItemGraph,
}

impl<'a> Reader<'a> {
    pub(super) fn new(doc: &'a Doc, limits: &'a Limits) -> Result<Self, Refused> {
        Ok(Self {
            doc,
            limits,
            index: by_id(&doc.index.0, "an id is defined twice")?,
            summaries: by_id(&doc.paths.0, "an id has two paths")?,
            local: HashMap::new(),
            unknown: 0,
            unlisted: 0,
            out: ItemGraph::default(),
        })
    }

    pub(super) fn read(mut self) -> Result<ItemGraph, Refused> {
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
        self.ties()?;
        if self.unknown > 0 {
            return Err(Refused::UnknownIds {
                count: self.unknown,
            });
        }
        if self.unlisted > 0 {
            let more = format!("{} more", self.unlisted);
            self.out.dropped.push(Dropped {
                what: "not listed",
                name: more,
            });
        }
        self.out.items.sort_by(|a, b| a.path.cmp(&b.path));
        self.out.edges.sort();
        self.out.edges.dedup();
        Ok(self.out)
    }

    /// One tie; the ties are counted as they are made, so a file cannot make more of them than `edges` before the refusal.
    fn tie(&mut self, edge: ItemEdge) -> Result<(), Refused> {
        if self.out.edges.len() >= self.limits.edges {
            return Err(Refused::TooMany {
                what: "ties",
                limit: self.limits.edges,
            });
        }
        self.out.edges.push(edge);
        Ok(())
    }

    /// A path that stays under `path_bytes`.
    fn within(&self, path: String) -> Result<String, Refused> {
        if path.len() > self.limits.path_bytes {
            return Err(Refused::TooMany {
                what: "item path bytes",
                limit: self.limits.path_bytes,
            });
        }
        Ok(path)
    }

    /// The module tree from `root`, one stack, no recursion: a depth limit and a visited set end any loop. A child that a
    /// module lists twice is taken once; a name that is not an identifier is dropped and named.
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
            let mut listed = HashSet::new();
            for child_id in &module.items {
                if !listed.insert(*child_id) {
                    continue;
                }
                let Some(child) = self.index.get(child_id).copied() else {
                    self.unknown += 1;
                    continue;
                };
                let (Some(name), Some(_)) = (&child.name, kind_of(child)) else {
                    continue;
                };
                if !is_identifier(name, self.limits.text_bytes) {
                    let name = clean(name, self.limits.text_bytes);
                    self.note("item name", name);
                    continue;
                }
                let child_path = self.within(format!("{path}::{name}"))?;
                self.tie(ItemEdge {
                    from: path.clone(),
                    to: child_path.clone(),
                    kind: EdgeKind::Contains,
                    file: None,
                    line: None,
                })?;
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
            self.note("span path", name);
            (None, None)
        }
    }

    /// The path of an id: a local item by the walk, an item of another crate by the file's `paths`. A segment of another crate's
    /// path that is not an identifier is [`Found::Hostile`] (it could shape the text of a tie), never a path.
    fn path_of(&self, id: u32) -> Result<Found, Refused> {
        if let Some(local) = self.local.get(&id) {
            return Ok(Found::Path(local.clone()));
        }
        let Some(summary) = self.summaries.get(&id) else {
            return Ok(Found::Unknown);
        };
        let joined = summary
            .path
            .iter()
            .map(|s| clean(s, self.limits.text_bytes))
            .collect::<Vec<_>>()
            .join("::");
        let plain = !summary.path.is_empty()
            && summary
                .path
                .iter()
                .all(|s| is_identifier(s, self.limits.text_bytes));
        let joined = self.within(joined)?;
        Ok(if plain {
            Found::Path(joined)
        } else {
            Found::Hostile(joined)
        })
    }

    /// Says what was left out of the answer; at most `Limits::dropped` entries are kept, the rest is only counted (one last
    /// entry says how many), so a hostile file cannot make the answer as big as itself.
    fn note(&mut self, what: &'static str, name: String) {
        if self.out.dropped.len() < self.limits.dropped {
            self.out.dropped.push(Dropped { what, name });
        } else {
            self.unlisted += 1;
        }
    }

    /// What an outside path looked like when it was refused, named in the answer.
    fn drop_outside(&mut self, name: String) {
        self.note("outside path", name);
    }

    /// `implements` and `supertrait` ties; run after the walk, so every local path is known.
    fn ties(&mut self) -> Result<(), Refused> {
        let ordered: BTreeMap<u32, &Item> = self.index.iter().map(|(k, v)| (*k, *v)).collect();
        for (id, item) in ordered {
            if let Some(tr) = &item.inner.tr
                && let Some(from) = self.local.get(&id).cloned()
            {
                for bound in &tr.bounds {
                    let Some(bound) = &bound.trait_bound else {
                        continue;
                    };
                    match self.path_of(bound.target.id)? {
                        Found::Hostile(name) => self.drop_outside(name),
                        Found::Path(to) => self.tie(ItemEdge {
                            from: from.clone(),
                            to,
                            kind: EdgeKind::Supertrait,
                            file: None,
                            line: None,
                        })?,
                        Found::Unknown => self.unknown += 1,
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
            let (from, to) = match (self.path_of(target.id)?, self.path_of(tr.id)?) {
                (Found::Path(from), Found::Path(to)) => (from, to),
                (Found::Hostile(name), _) | (_, Found::Hostile(name)) => {
                    self.drop_outside(name);
                    continue;
                }
                _ => {
                    self.unknown += 1;
                    continue;
                }
            };
            let (file, line) = self.place(item);
            self.tie(ItemEdge {
                from,
                to,
                kind: EdgeKind::Implements,
                file,
                line,
            })?;
        }
        Ok(())
    }
}
