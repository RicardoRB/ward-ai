//! The type facts of Rust files: the type of an expression and the target of a call, from what the
//! project's own files declare, its crates and modules, and the standard names the table lists.
//! Anything else is unknown, and the rules that read a type report nothing for it (#681).
mod index;
mod infer;
mod lower;
mod std_table;

use crate::domain::dependency::{RustCrate, RustProjectLayout};
pub use std_table::is_iterator;
use index::Index;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, TypeFacts};
use ward_analysis_api::domain::types::{FactKind, SpanFacts, UnitTypeFacts};

/// The name of the manifest the layout of a project is read from.
pub const MANIFEST: &str = "Cargo.toml";

/// The Rust type facts: none until [`TypeFacts::for_project`] gives the project.
#[derive(Default)]
pub struct RustTypeFacts {
    project: Option<Project>,
}

/// How many parsed files stay in memory when the files are parsed as they are asked for: the rules
/// of a file ask for its facts one after the other, so the files being analysed are the ones asked.
const RESIDENT_TREES: usize = 96;

/// The tree of each file read, by path, and the paths from the oldest to the newest.
type Held = (BTreeMap<String, Arc<SyntaxNode>>, VecDeque<String>);

struct Project {
    index: Index,
    trees: Mutex<Held>,
    /// Parses a file whose tree is not held; none when every tree was given.
    frontend: Option<Arc<dyn LanguageFrontend>>,
}

impl Project {
    /// The tree of `unit`: the one held, else parsed now and kept for the next questions, while the
    /// oldest of the files parsed here are let go.
    fn tree_of(&self, unit: &SourceUnit) -> Option<Arc<SyntaxNode>> {
        if let Some(tree) = self.trees.lock().unwrap_or_else(PoisonError::into_inner).0.get(unit.path()) {
            return Some(Arc::clone(tree));
        }
        let tree = Arc::new(self.frontend.as_ref()?.parse(unit).tree);
        let mut held = self.trees.lock().unwrap_or_else(PoisonError::into_inner);
        if held.0.insert(unit.path().to_owned(), Arc::clone(&tree)).is_none() {
            held.1.push_back(unit.path().to_owned());
        }
        while held.1.len() > RESIDENT_TREES {
            if let Some(oldest) = held.1.pop_front() {
                held.0.remove(&oldest);
            }
        }
        Some(tree)
    }
}

impl RustTypeFacts {
    /// Facts that know no file yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The facts of the files `trees` by path, under the crates of `layout`.
    #[must_use]
    pub fn of(layout: RustProjectLayout, trees: BTreeMap<String, SyntaxNode>) -> Self {
        let index = Index::build(layout, &trees);
        let trees = trees.into_iter().map(|(path, tree)| (path, Arc::new(tree))).collect();
        Self { project: Some(Project { index, trees: Mutex::new((trees, VecDeque::new())), frontend: None }) }
    }

    /// The facts of a project whose declarations are `declarations` (the tree of each file with the
    /// bodies of its functions left out, by path) under the crates of `layout`. A file is parsed
    /// whole, by `frontend`, only when its facts are asked.
    #[must_use]
    pub fn declared(layout: RustProjectLayout, declarations: &BTreeMap<String, SyntaxNode>, frontend: Arc<dyn LanguageFrontend>) -> Self {
        let index = Index::build(layout, declarations);
        Self { project: Some(Project { index, trees: Mutex::new((BTreeMap::new(), VecDeque::new())), frontend: Some(frontend) }) }
    }
}

impl TypeFacts for RustTypeFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(project) = &self.project else { return Arc::new(UnitTypeFacts::default()) };
        if spans.is_empty() || !kinds.iter().any(|kind| matches!(kind, FactKind::Type | FactKind::Call)) {
            return Arc::new(UnitTypeFacts::default());
        }
        let Some(tree) = project.tree_of(unit) else { return Arc::new(UnitTypeFacts::default()) };
        let wanted: BTreeSet<String> = spans.iter().map(UnitTypeFacts::key).collect();
        let mut answers: BTreeMap<String, SpanFacts> = infer::facts_of_file(&project.index, unit.path(), &tree);
        answers.retain(|key, _| wanted.contains(key));
        for facts in answers.values_mut() {
            if !kinds.contains(&FactKind::Type) {
                facts.ty = None;
            }
            if !kinds.contains(&FactKind::Call) {
                facts.call = None;
            }
        }
        Arc::new(UnitTypeFacts::new(answers))
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let rust: Vec<&SourceUnit> = project.units.iter().filter(|unit| unit.language() == AnalysisLanguage::Rust).collect();
        // Every file is parsed again on each run, warm ones too, so the parses share the analysis threads.
        let trees: BTreeMap<String, SyntaxNode> = project.limit.map(&rust, |unit| (unit.path().to_owned(), project.frontend.parse(unit).tree)).into_iter().collect();
        Some(Arc::new(Self::of(layout_of(&project.files), trees)))
    }

    /// Everything one file reads of another: the declarations of every item, as the index holds them.
    fn project_digest(&self) -> String {
        self.project.as_ref().map(|project| format!("{:?}", project.index)).unwrap_or_default()
    }
}

/// The crates of a project from its `Cargo.toml` files by path: each file with a `[package]` name
/// is a crate whose sources are under `src` beside it.
#[must_use]
pub fn layout_of(files: &BTreeMap<String, String>) -> RustProjectLayout {
    let crates = files
        .iter()
        .filter(|(path, _)| path.as_str() == MANIFEST || path.ends_with("/Cargo.toml"))
        .filter_map(|(path, text)| {
            let directory = path.strip_suffix(MANIFEST)?.trim_end_matches('/');
            let source_directory = if directory.is_empty() { "src".to_owned() } else { format!("{directory}/src") };
            Some(RustCrate { name: package_name(text)?.replace('-', "_"), source_directory })
        })
        .collect();
    RustProjectLayout::new(crates)
}

/// The `name` under `[package]`.
fn package_name(manifest: &str) -> Option<String> {
    let mut in_package = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package && let Some(rest) = line.strip_prefix("name") {
            let value = rest.trim_start().strip_prefix('=')?.trim();
            return value.strip_prefix('"').and_then(|v| v.split('"').next()).map(str::to_owned);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crates_of_a_project_are_its_manifests_with_a_package_name() {
        let files = BTreeMap::from([
            ("Cargo.toml".to_owned(), "[workspace]\nmembers = [\"util\"]\n".to_owned()),
            ("util/Cargo.toml".to_owned(), "[package]\nname = \"my-util\"\n[dependencies]\nname = \"x\"\n".to_owned()),
        ]);
        let layout = layout_of(&files);
        assert_eq!(layout.module_of("util/src/a/b.rs").map(|m| m.name()), Some("my_util::a::b".to_owned()));
        assert_eq!(layout.module_of("src/lib.rs"), None);
    }
}
