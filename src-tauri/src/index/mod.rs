//! The vault index: facts about every notebook (titles, headings, tags, links)
//! kept in memory, plus the tantivy full-text index on disk. Both are caches
//! built from the files and can be rebuilt at any time.

pub mod cards;
pub mod links;
pub mod notes;
pub mod search;
pub mod tasks;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use notes::NoteInfo;
use search::SearchIndex;

use crate::commands::search::LinkGraph;
use crate::error::AppResult;
use crate::vault::tree::{list_notebooks, scan_vault};

pub struct VaultIndex {
    pub root: PathBuf,
    pub notes: HashMap<String, NoteInfo>,
    pub search: SearchIndex,
}

impl VaultIndex {
    /// Read every notebook and (re)build the search index.
    pub fn build(root: &Path, index_dir: &Path) -> AppResult<Self> {
        let search = SearchIndex::open(index_dir)?;
        let tree = scan_vault(root)?;
        let notes: HashMap<String, NoteInfo> = list_notebooks(&tree)
            .into_iter()
            .filter_map(|p| notes::read_note(root, &p).map(|n| (p, n)))
            .collect();
        search.rebuild(notes.values())?;
        Ok(Self {
            root: root.to_path_buf(),
            notes,
            search,
        })
    }

    /// Re-read one notebook after it changed (or vanished).
    pub fn refresh(&mut self, rel: &str) -> AppResult<()> {
        match notes::read_note(&self.root, rel) {
            Some(n) => {
                self.search.update(rel, Some(&n))?;
                self.notes.insert(rel.to_string(), n);
            }
            None => {
                self.search.update(rel, None)?;
                self.notes.remove(rel);
            }
        }
        Ok(())
    }

    /// Drop notebooks that no longer exist and add new ones (after renames/moves).
    pub fn sync_with_disk(&mut self) -> AppResult<()> {
        let tree = scan_vault(&self.root)?;
        let on_disk = list_notebooks(&tree);
        let gone: Vec<String> = self
            .notes
            .keys()
            .filter(|k| !on_disk.contains(k))
            .cloned()
            .collect();
        for g in gone {
            self.refresh(&g)?;
        }
        for p in on_disk {
            if !self.notes.contains_key(&p) {
                self.refresh(&p)?;
            }
        }
        Ok(())
    }

    pub fn resolve(&self, target: &str, from: &str) -> Option<String> {
        links::resolve(self.notes.values(), target, from)
    }

    pub fn backlinks(&self, to: &str) -> Vec<links::Backlink> {
        let all: Vec<&NoteInfo> = self.notes.values().collect();
        links::backlinks(&all, to)
    }

    pub fn graph(&self) -> LinkGraph {
        let mut notes: Vec<String> = self.notes.keys().cloned().collect();
        notes.sort();
        let place: HashMap<&str, usize> = notes
            .iter()
            .enumerate()
            .map(|(i, p)| (p.as_str(), i))
            .collect();
        let mut links = BTreeSet::new();
        let mut missing: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for n in self.notes.values() {
            for l in &n.links {
                match self.resolve(&l.target, &n.path) {
                    Some(to) if to != n.path => {
                        let (a, b) = (place[n.path.as_str()], place[to.as_str()]);
                        links.insert((a.min(b), a.max(b)));
                    }
                    Some(_) => {}
                    // `[[spice:run.raw]]` shows a file; it isn't a link.
                    None if l.target.contains(':') => {}
                    None => {
                        let t = l.target.trim().to_string();
                        missing.entry(t).or_default().insert(n.path.clone());
                    }
                }
            }
        }
        LinkGraph {
            links: links.into_iter().collect(),
            missing: missing
                .into_iter()
                .map(|(t, from)| (t, from.into_iter().collect()))
                .collect(),
            notes,
        }
    }

    /// Tags with how many notebooks use each, most used first.
    pub fn tags(&self) -> Vec<(String, usize)> {
        let mut counts: HashMap<String, usize> = HashMap::new();
        for n in self.notes.values() {
            for t in &n.tags {
                *counts.entry(t.to_lowercase()).or_default() += 1;
            }
        }
        let mut v: Vec<_> = counts.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v
    }
}
