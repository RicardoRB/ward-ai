//! What each unit reads from the files around it, for the keys of its cached outcome: the read
//! surfaces of the files it depends on, and, for a TypeScript or JavaScript unit, what the type
//! facts read of those files and the files that their imports name. A unit whose checks ask for
//! the trees of those files, as a markup check does, is also keyed on them (see `trees_digest`).
//! Neither a comment nor the place of a declaration is part of either.

use super::prepared::PreparedRule;
use super::related::Related;
use crate::domain::flow::taint::{FileSurface, ProjectCalls};
use crate::domain::views::is_comment;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::Hash;
use std::sync::OnceLock;
use ward_analysis_api::application::{DigestHasher, sha256_bytes};
use ward_analysis_api::domain::ir::{AnalysisLanguage, ControlFlowGraph, DependencyEdge, SyntaxNode};

/// What one file gives the units that read it: the digest of its read surface for each language
/// of those units, and whether a proof of its graphs reads whole bodies.
#[derive(Default)]
pub(super) struct Surface {
    pub(super) digests: Vec<(AnalysisLanguage, String)>,
    pub(super) whole: bool,
    /// The digest of what the rules of the file's own language read about it from the whole
    /// project (see `RuleCheck::write_reads`); empty when none reads anything.
    pub(super) reads: String,
}

impl Surface {
    /// The digest of what a unit of `language` reads; empty when no unit of it reads the file.
    pub(super) fn digest(&self, language: AnalysisLanguage) -> &str {
        self.digests.iter().find(|(read_by, _)| *read_by == language).map_or("", |(_, digest)| digest.as_str())
    }
}

/// The read surfaces of every file, by number, and of every dependency component, by number and
/// reading language; empty when no taint rule reads other files.
#[derive(Default)]
pub(super) struct ReadKeys {
    surfaces: Vec<Surface>,
    components: Vec<BTreeMap<AnalysisLanguage, String>>,
    /// The digest of all the graphs of each file, computed for the first unit whose proofs read
    /// whole bodies of it.
    graphs: Vec<OnceLock<String>>,
}

/// The digest of `tree` without its comments and without the places of its nodes: the kinds, the
/// fields and the shape in preorder, which is all a reader of a related tree sees.
pub(super) fn tree_digest(tree: &SyntaxNode) -> String {
    let mut hasher = DigestHasher::default();
    let mut pending = vec![tree];
    while let Some(node) = pending.pop() {
        let parts: Vec<&SyntaxNode> = node.children.iter().filter(|child| !is_comment(child)).collect();
        (node.kind.as_str(), parts.len(), node.fields.iter().count()).hash(&mut hasher);
        node.fields.iter().for_each(|field| field.hash(&mut hasher));
        pending.extend(parts.into_iter().rev());
    }
    hasher.hex()
}

impl ReadKeys {
    /// The digest of all the graphs of the file numbered `file`, `graphs`, without places. No call
    /// of the project changes it.
    fn graphs_digest(&self, file: usize, graphs: &[ControlFlowGraph]) -> &str {
        self.graphs[file].get_or_init(|| FileSurface::of(graphs, &ProjectCalls::default(), sha256_bytes).graphs_digest())
    }
}

// The surface of the graphs a rule reads, and its cache keys.
impl Related {
    /// What the unit at `path` reads from other files, as a digest of their text: empty when it
    /// depends on no file.
    pub(super) fn digest_of(&self, path: &str) -> String {
        let Some(&id) = self.ids.get(path) else { return String::new() };
        if self.texts[id as usize].is_none() || self.closure[id as usize].is_empty() {
            return String::new();
        }
        let closure = self.closure[id as usize].ids();
        self.with_imports(id, &closure, self.text_digest(&closure))
    }

    /// `digest`, for a TypeScript or JavaScript unit also over the file that each import of the
    /// unit and of the files of its `closure` names: the same files with the same texts give
    /// other types when an import comes to name another of them (tsconfig `paths`).
    fn with_imports(&self, id: u32, closure: &[u32], digest: String) -> String {
        if !matches!(self.languages[id as usize], Some(AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript)) {
            return digest;
        }
        let mut hasher = DigestHasher::default();
        digest.hash(&mut hasher);
        std::iter::once(&id).chain(closure).for_each(|file| self.imports[*file as usize].hash(&mut hasher));
        hasher.hex()
    }

    /// The digest of the names and texts of `files`.
    fn text_digest(&self, files: &[u32]) -> String {
        let mut hasher = DigestHasher::default();
        for &file in files {
            (&self.names[file as usize], &self.texts[file as usize]).hash(&mut hasher);
        }
        hasher.hex()
    }

    /// What the file numbered `file` gives the units that read it, for each language of those
    /// units as the rules of that language read it (see [`FileSurface`]): a rule of another
    /// language may read more of it, such as whole bodies its project summaries do not cover.
    pub(super) fn surface_of(&self, file: usize, calls: &BTreeMap<usize, ProjectCalls>, rules: &[PreparedRule]) -> Surface {
        let none = ProjectCalls::default();
        let surface = FileSurface::of(&self.graphs[file], calls.get(&self.group_of[file]).unwrap_or(&none), sha256_bytes);
        let mut hasher = DigestHasher::default();
        self.names[file].hash(&mut hasher);
        surface.write(&mut hasher);
        if let Some(facts) = &self.facts[file] {
            facts.hash(&mut hasher);
        }
        let digests = self
            .reader_languages(file)
            .into_iter()
            .map(|language| {
                let mut read = hasher.clone();
                for compiled in rules.iter().filter(|rule| rule.runnable.contains(&language)).filter_map(|rule| rule.rule.as_ref()) {
                    compiled.write_surface(&surface, &mut read);
                }
                (language, read.hex())
            })
            .collect();
        Surface { digests, whole: surface.whole(), reads: self.reads_of(file, &surface, rules) }
    }

    /// What the rules of the language of the file numbered `file` read about it from the whole
    /// project, as a digest; empty when they read nothing.
    fn reads_of(&self, file: usize, surface: &FileSurface<'_>, rules: &[PreparedRule]) -> String {
        let Some(language) = self.languages[file] else { return String::new() };
        let mut hasher = DigestHasher::default();
        let mut wrote = false;
        for compiled in rules.iter().filter(|rule| rule.runnable.contains(&language)).filter_map(|rule| rule.rule.as_ref()) {
            wrote |= compiled.write_reads(surface, &mut hasher);
        }
        if wrote { hasher.hex() } else { String::new() }
    }

    /// The languages of the units that read the file numbered `file`: its own and those of the
    /// files that depend on it, whose rules read its graphs too.
    pub(super) fn reader_languages(&self, file: usize) -> Vec<AnalysisLanguage> {
        let mut found: Vec<AnalysisLanguage> = self.languages[file].into_iter().collect();
        for reader in self.dependents[file].ids() {
            if let Some(language) = self.languages[reader as usize].filter(|language| !found.contains(language)) {
                found.push(language);
            }
        }
        found
    }

    /// The read keys of the files whose surfaces are `surfaces`, by file number.
    pub(super) fn read_keys(&self, surfaces: Vec<Surface>) -> ReadKeys {
        let components = self
            .components
            .iter()
            .map(|members| {
                let files = members.files.ids();
                let languages: BTreeSet<AnalysisLanguage> = files.iter().flat_map(|file| surfaces[*file as usize].digests.iter().map(|(language, _)| *language)).collect();
                languages
                    .into_iter()
                    .map(|language| {
                        let mut hasher = DigestHasher::default();
                        files.iter().for_each(|file| surfaces[*file as usize].digest(language).hash(&mut hasher));
                        (language, hasher.hex())
                    })
                    .collect()
            })
            .collect();
        let graphs = surfaces.iter().map(|_| OnceLock::new()).collect();
        ReadKeys { surfaces, components, graphs }
    }

    /// What the unit at `path` reads from other files, for the key of its cached outcome: what its
    /// rules read about it from the whole project (the values that callers pass its methods, the
    /// tainted fields it names), and the read surfaces of the files it depends on (a dependency
    /// component as one digest of its files), so an edit that changes no surface, such as a method
    /// body whose summaries stay the same, leaves the key as it was. The surfaces of TypeScript
    /// and JavaScript files also hold what the type facts read of them.
    pub(super) fn read_key(&self, keys: &ReadKeys, path: &str) -> String {
        let mut key = self.read_key_of_files(keys, path);
        key.push_str(self.outside.files.get(path).map_or("", String::as_str));
        let reads = self.ids.get(path).and_then(|id| keys.surfaces.get(*id as usize)).map_or("", |surface| surface.reads.as_str());
        if reads.is_empty() {
            return key;
        }
        let mut hasher = DigestHasher::default();
        (&key, reads).hash(&mut hasher);
        hasher.hex()
    }

    /// The part of `read_key` that the files the unit depends on give.
    fn read_key_of_files(&self, keys: &ReadKeys, path: &str) -> String {
        let Some(&id) = self.ids.get(path) else { return String::new() };
        let closure = self.closure[id as usize].ids();
        if keys.surfaces.is_empty() {
            return self.digest_of(path);
        }
        let whole = keys.surfaces[id as usize].whole || closure.iter().any(|file| keys.surfaces[*file as usize].whole);
        if whole {
            return self.whole_key(keys, id, path, &closure);
        }
        if closure.is_empty() {
            return String::new();
        }
        let Some(language) = self.languages[id as usize] else { return self.digest_of(path) };
        let mut hasher = DigestHasher::default();
        let mut seen = BTreeSet::new();
        for &file in &closure {
            match self.component[file as usize] {
                Some(component) if seen.insert(component) => keys.components[component as usize].get(&language).hash(&mut hasher),
                Some(_) => {}
                None => keys.surfaces[file as usize].digest(language).hash(&mut hasher),
            }
        }
        self.with_imports(id, &closure, hasher.hex())
    }

    /// The part of `read_key` of a unit whose proofs read whole bodies: all the graphs of the
    /// files of its `closure` and of those that depend on them, and the surfaces of the closure.
    fn whole_key(&self, keys: &ReadKeys, id: u32, path: &str, closure: &[u32]) -> String {
        let Some(language) = self.languages[id as usize] else { return self.digest_of(path) };
        let mut read = closure.to_vec();
        read.extend(self.dependents_around(path, closure));
        read.sort_unstable();
        let mut hasher = DigestHasher::default();
        for file in read {
            (&self.names[file as usize], keys.graphs_digest(file as usize, &self.graphs[file as usize])).hash(&mut hasher);
        }
        closure.iter().for_each(|file| keys.surfaces[*file as usize].digest(language).hash(&mut hasher));
        self.with_imports(id, closure, hasher.hex())
    }
}

// The second key part of a unit that reads trees.
impl Related {
    /// The digest of the trees that the unit at `path` may read: the names and trees of the files
    /// it depends on, and the files that their imports and its own name. None when one of those
    /// trees has no digest, so that no entry can hold what the unit read.
    pub(super) fn trees_digest(&self, path: &str) -> Option<String> {
        let id = *self.ids.get(path)?;
        let closure = self.closure[id as usize].ids();
        let mut hasher = DigestHasher::default();
        for &file in &closure {
            if self.trees[file as usize].is_some() {
                (&self.names[file as usize], self.tree_digests[file as usize].as_ref()?).hash(&mut hasher);
            }
        }
        Some(self.with_imports(id, &closure, hasher.hex()))
    }
}

/// The digest of the file each import of a TypeScript or JavaScript file of `edges` names, by the
/// path of the importing file; `languages` gives the language of each unit.
pub(super) fn imports_of<'a>(edges: &'a [DependencyEdge], languages: &BTreeMap<&str, AnalysisLanguage>) -> BTreeMap<&'a str, String> {
    let mut named: BTreeMap<&str, BTreeSet<(&str, &str)>> = BTreeMap::new();
    for edge in edges {
        if matches!(languages.get(edge.from.as_str()), Some(AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript)) {
            named.entry(&edge.from).or_default().insert((&edge.reference.specifier, &edge.to));
        }
    }
    named
        .into_iter()
        .map(|(from, imports)| {
            let mut hasher = DigestHasher::default();
            imports.hash(&mut hasher);
            (from, hasher.hex())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    fn node(kind: &'static str, offset: usize, children: Vec<SyntaxNode>) -> SyntaxNode {
        let span = Span::new(1, offset + 1, 1, offset + 2, offset, offset + 1).expect("span");
        let mut node = SyntaxNode::leaf(kind, span);
        node.children = children.into();
        node
    }

    /// Names every part of a node, so that a new one does not compile until it is looked at: the
    /// digest must hold it, or verify mode must move it as it moves the place.
    #[test]
    fn every_part_of_a_node_is_hashed_or_is_its_place() {
        let SyntaxNode { kind, span, fields, children } = node("program", 2, Vec::new());
        assert_eq!((kind.as_str(), span.start_offset(), fields.iter().count(), children.len()), ("program", 2, 0, 0));
    }

    #[test]
    fn the_tree_digest_leaves_out_comments_and_places_and_holds_the_shape() {
        let base = tree_digest(&node("program", 0, vec![node("statement", 0, vec![node("name", 0, vec![])]), node("statement", 1, vec![])]));
        let moved = node("program", 5, vec![node("comment", 5, vec![]), node("statement", 9, vec![node("skipped", 9, vec![]), node("name", 10, vec![])]), node("statement", 11, vec![])]);
        assert_eq!(tree_digest(&moved), base);
        let nested = node("program", 0, vec![node("statement", 0, vec![node("name", 0, vec![]), node("statement", 1, vec![])])]);
        assert_ne!(tree_digest(&nested), base, "the same kinds in another shape");
    }
}
