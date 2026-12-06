//! Gives a rule that follows calls into other files the graphs of the files its unit depends on,
//! directly or through others. Each file is parsed and lowered once per run; a file that does not
//! parse has no graphs.

use super::frontend::FrontendSupport;
use super::subtypes;
use super::symbols::{edges, summaries};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{ControlFlowGraph, FileSummary, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use crate::domain::check::RelatedFile;
use crate::domain::flow::taint::may_vouch;

/// The graphs of the files each unit reaches through its dependencies.
#[derive(Default)]
pub(super) struct Related {
    closure: BTreeMap<String, Vec<String>>,
    /// The files that depend, directly or through others, on each file.
    dependents: BTreeMap<String, Vec<String>>,
    graphs: BTreeMap<String, Vec<ControlFlowGraph>>,
    trees: BTreeMap<String, Arc<RelatedFile>>,
    /// A digest of the text of each unit's closure, empty when it depends on no file.
    digests: BTreeMap<String, String>,
}

impl Related {
    /// Reads the dependencies of `units`; empty when `dependencies` is.
    pub(super) fn build(
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
        dependencies: &[DependencySupport],
    ) -> Self {
        if dependencies.is_empty() {
            return Self::default();
        }
        let summaries = summaries(units, frontends, dependencies);
        let mut next: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut previous: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for edge in edges(units, dependencies, &summaries) {
            previous.entry(edge.to.clone()).or_default().insert(edge.from.clone());
            next.entry(edge.from).or_default().insert(edge.to);
        }
        let subtypes = Subtypes { files: subtypes::index(units), summaries: &summaries };
        let closure = units
            .iter()
            .map(|unit| (unit.path().to_owned(), closure_of(unit.path(), &next, &subtypes)))
            .collect();
        let dependents = previous
            .keys()
            .map(|path| (path.clone(), reached(path, &previous)))
            .collect();
        let digests = digests_of(units, &closure);
        let (graphs, trees) = lowered(units, frontends);
        Self {
            closure,
            dependents,
            graphs,
            trees,
            digests,
        }
    }

    /// What the unit at `path` reads from other files, as a digest of their text: part of the key
    /// of its cached outcome, so editing a dependency analyses the unit again.
    pub(super) fn digest_of(&self, path: &str) -> &str {
        self.digests.get(path).map_or("", String::as_str)
    }

    /// The files that the unit at `path` depends on and that parsed, with their trees, in path
    /// order.
    pub(super) fn files_of(&self, path: &str) -> Arc<Vec<Arc<RelatedFile>>> {
        Arc::new(
            self.closure
                .get(path)
                .into_iter()
                .flatten()
                .filter_map(|other| self.trees.get(other).cloned())
                .collect(),
        )
    }

    /// The graphs of the files that the unit at `path` depends on, in path order. When the unit's
    /// own graphs or theirs have a null check that a membership may vouch for, also the graphs of
    /// the files that depend on them: the proof reads every place that can write to the
    /// collection.
    pub(super) fn of(&self, path: &str, own: &[ControlFlowGraph]) -> Arc<Vec<ControlFlowGraph>> {
        let closure = self.closure.get(path).map_or(&[][..], Vec::as_slice);
        let mut related = self.graphs_of(closure);
        if may_vouch(own) || may_vouch(&related) {
            let around = self.dependents_around(path, closure);
            related.extend(self.graphs_of(&around));
        }
        Arc::new(related)
    }

    fn graphs_of<'p>(&self, paths: impl IntoIterator<Item = &'p String>) -> Vec<ControlFlowGraph> {
        paths.into_iter().filter_map(|other| self.graphs.get(other)).flatten().cloned().collect()
    }

    /// The files that depend, directly or through others, on the file at `path` or on a file it
    /// depends on, and are neither of those; in path order.
    fn dependents_around(&self, path: &str, closure: &[String]) -> BTreeSet<String> {
        let mut around: BTreeSet<&str> = closure.iter().map(String::as_str).collect();
        around.insert(path);
        around
            .iter()
            .flat_map(|file| self.dependents.get(*file).into_iter().flatten())
            .filter(|file| !around.contains(file.as_str()))
            .cloned()
            .collect()
    }
}

fn digests_of(
    units: &[SourceUnit],
    closure: &BTreeMap<String, Vec<String>>,
) -> BTreeMap<String, String> {
    let texts: BTreeMap<&str, String> = units
        .iter()
        .map(|unit| (unit.path(), sha256(unit.text())))
        .collect();
    closure
        .iter()
        .filter(|(_, files)| !files.is_empty())
        .map(|(path, files)| {
            let joined: String = files
                .iter()
                .map(|file| format!("{file}:{};", texts.get(file.as_str()).map_or("", String::as_str)))
                .collect();
            (path.clone(), sha256(&joined))
        })
        .collect()
}

/// The Java files that extend or implement a type, by its simple name, and what each file declares.
struct Subtypes<'a> {
    files: BTreeMap<String, BTreeSet<String>>,
    summaries: &'a BTreeMap<String, FileSummary>,
}

impl Subtypes<'_> {
    /// The files that extend or implement a type that the file at `path` declares.
    fn declared_in(&self, path: &str) -> BTreeSet<&String> {
        let declared = self.summaries.get(path).into_iter().flat_map(|summary| &summary.declared);
        declared.filter_map(|symbol| self.files.get(subtypes::simple(&symbol.name))).flatten().collect()
    }
}

/// The files the file at `path` depends on, directly or through others, and the files that
/// implement a type that it or one of them declares, with what those depend on.
fn closure_of(path: &str, next: &BTreeMap<String, BTreeSet<String>>, subtypes: &Subtypes<'_>) -> Vec<String> {
    let mut seen: BTreeSet<String> = reached(path, next).into_iter().collect();
    let mut pending: VecDeque<String> = seen.iter().cloned().collect();
    pending.push_back(path.to_owned());
    while let Some(file) = pending.pop_front() {
        for subtype in subtypes.declared_in(&file) {
            if subtype != path && seen.insert(subtype.clone()) {
                pending.push_back(subtype.clone());
                for other in reached(subtype, next) {
                    if other != path && seen.insert(other.clone()) {
                        pending.push_back(other);
                    }
                }
            }
        }
    }
    seen.into_iter().collect()
}

fn reached(path: &str, next: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut pending: Vec<&String> = next.get(path).into_iter().flatten().collect();
    while let Some(file) = pending.pop() {
        if file != path && seen.insert(file.clone()) {
            pending.extend(next.get(file).into_iter().flatten());
        }
    }
    seen.into_iter().collect()
}

/// The graphs and the tree of each unit that parses.
type Lowered = (BTreeMap<String, Vec<ControlFlowGraph>>, BTreeMap<String, Arc<RelatedFile>>);

fn lowered(units: &[SourceUnit], frontends: &[FrontendSupport]) -> Lowered {
    let mut graphs = BTreeMap::new();
    let mut trees = BTreeMap::new();
    for unit in units {
        let Some(support) = frontends.iter().find(|f| f.language() == unit.language()) else {
            continue;
        };
        let Some(lowering) = support.flow() else {
            continue;
        };
        let Some(parsed) = support.parse(unit) else {
            continue;
        };
        if parsed.diagnostics.is_empty() {
            graphs.insert(
                unit.path().to_owned(),
                lowering.lower(unit, &parsed.tree).graphs,
            );
            let file = RelatedFile {
                unit: unit.clone(),
                tree: parsed.tree,
            };
            trees.insert(unit.path().to_owned(), Arc::new(file));
        }
    }
    (graphs, trees)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, DependencyEdge, Reference, Span, SyntaxNode, Symbol};
    use ward_analysis_api::domain::port::{DependencyResolver, FileSummarizer, LanguageFrontend, ParseResult};

    /// Parses every file into one leaf, which is all the lowering of a test needs.
    struct OneLeaf;

    impl LanguageFrontend for OneLeaf {
        fn parse(&self, _: &SourceUnit) -> ParseResult {
            ParseResult { tree: SyntaxNode::leaf("x", span()), diagnostics: Vec::new() }
        }
    }

    /// Declares one type per file, named like the file.
    struct DeclaresItsFile;

    impl FileSummarizer for DeclaresItsFile {
        fn summarize(&self, unit: &SourceUnit, _: &SyntaxNode) -> FileSummary {
            let name = unit.path().trim_end_matches(".java").to_owned();
            let symbol = Symbol { name, span: span(), kind: String::new(), detail: String::new() };
            FileSummary::declarations(unit.path(), Vec::new(), Vec::new(), vec![symbol])
        }
    }

    /// Reports the edges it was built with.
    struct Edges(Vec<(&'static str, &'static str)>);

    impl DependencyResolver for Edges {
        fn resolve(&self, _: &[FileSummary]) -> Vec<DependencyEdge> {
            let reference = Reference { specifier: "x".to_owned(), span: span(), type_checking: false };
            self.0
                .iter()
                .map(|(from, to)| DependencyEdge { from: (*from).to_owned(), to: (*to).to_owned(), reference: reference.clone() })
                .collect()
        }
    }

    fn span() -> Span {
        Span::new(1, 1, 1, 2, 0, 1).expect("span")
    }

    fn closures(files: &[(&str, &str)], edges: Vec<(&'static str, &'static str)>) -> Related {
        let units: Vec<SourceUnit> =
            files.iter().map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Java, *text).expect("unit")).collect();
        let frontend = Arc::new(OneLeaf) as Arc<dyn LanguageFrontend>;
        let support = vec![FrontendSupport::new(AnalysisLanguage::Java, frontend)];
        let dependencies = vec![DependencySupport {
            language: AnalysisLanguage::Java,
            summarizer: Arc::new(DeclaresItsFile),
            resolver: Arc::new(Edges(edges)),
        }];
        Related::build(&units, &support, &dependencies)
    }

    #[test]
    fn an_implementor_of_a_type_the_unit_can_see_joins_its_closure_with_what_it_reaches() {
        let related = closures(
            &[
                ("Page.java", "class Page {}"),
                ("Renderer.java", "interface Renderer {}"),
                ("Html.java", "class Html implements Renderer<String>, Other {}"),
                ("Deep.java", "class Deep extends Html {}"),
                ("Alone.java", "class Alone {}"),
                ("Helper.java", "class Helper {}"),
            ],
            vec![("Page.java", "Renderer.java"), ("Html.java", "Helper.java")],
        );
        assert_eq!(related.closure["Page.java"], ["Deep.java", "Helper.java", "Html.java", "Renderer.java"]);
        assert!(related.closure["Alone.java"].is_empty());
    }

    #[test]
    fn a_file_is_never_in_its_own_closure_and_qualified_supertypes_are_read_by_their_simple_name() {
        let related = closures(
            &[
                ("Base.java", "class Base extends Object {}"),
                ("Sub.java", "class Sub extends shop.Base {}"),
                ("Bound.java", "class Bound { void m(@RequestBody final Dto dto) {} }"),
                ("Dto.java", "class Dto {}"),
            ],
            vec![("Sub.java", "Base.java")],
        );
        assert_eq!(related.closure["Base.java"], ["Sub.java"]);
        assert_eq!(related.closure["Dto.java"], ["Bound.java"]);
        assert_eq!(related.closure["Sub.java"], ["Base.java"]);
    }
}
