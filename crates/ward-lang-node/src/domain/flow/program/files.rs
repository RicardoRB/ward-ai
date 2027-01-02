//! The file that holds a sink and the files it depends on, as 0.12.x's `NodeProgramFiles`,
//! `NodeProgramFile` and `NodeProgramIndex` read them: each tree with the parent of each node, its
//! scopes, and the binding that each name resolves to. A file's index is built when first read, so
//! a file the analysis never reaches costs nothing.

use super::super::names::{directory_of, module_of, resolve};
use crate::domain::scopes::{NodeScopes, declared_names};
use crate::domain::syntax::text;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::scope::{Binding, UnitScopes};
use ward_analysis_engine::domain::check::RelatedFiles;

/// A file of the analysis, by its position: the file with the sink is [`OWN`].
pub(super) type FileId = usize;

/// The file that holds the sink.
pub(super) const OWN: FileId = 0;

const IDENTIFIER: &str = "Identifier";
const EXPORT: &str = "export";

/// What a file is read through.
pub(super) struct Index<'a> {
    pub(super) scopes: Arc<UnitScopes>,
    /// The node that holds each node, by the address of the node.
    parents: HashMap<usize, &'a SyntaxNode>,
    /// The identifier tokens by start offset.
    names: HashMap<usize, &'a SyntaxNode>,
    /// The position in the references of the scopes of the first reference at each start offset.
    references: HashMap<usize, usize>,
}

/// The files of one analysis.
pub(super) struct Files<'a> {
    unit: &'a SourceUnit,
    paths: Vec<&'a str>,
    /// The tree of the file with the sink.
    root: &'a SyntaxNode,
    /// The other files, in the order of `units`, whose trees are read when first indexed.
    related: &'a RelatedFiles,
    modules: HashMap<String, FileId>,
    indexes: RefCell<HashMap<FileId, Rc<Index<'a>>>>,
}

impl<'a> Files<'a> {
    /// The file with the sink and the files it depends on.
    pub(super) fn new(unit: &'a SourceUnit, root: &'a SyntaxNode, related: &'a RelatedFiles) -> Self {
        let mut paths = vec![unit.path()];
        let mut modules = HashMap::new();
        for other in related.paths() {
            modules.entry(module_of(other)).or_insert(paths.len());
            paths.push(other);
        }
        Self {
            unit,
            paths,
            root,
            related,
            modules,
            indexes: RefCell::new(HashMap::new()),
        }
    }

    pub(super) fn path(&self, file: FileId) -> &str {
        self.paths[file]
    }

    pub(super) fn index(&self, file: FileId) -> Rc<Index<'a>> {
        if let Some(known) = self.indexes.borrow().get(&file) {
            return Rc::clone(known);
        }
        let built = Rc::new(if file == OWN {
            index_of(self.unit.path(), self.unit.language(), declared_names(self.unit), self.root)
        } else {
            let at = file - 1;
            index_of(self.paths[file], self.related.language(at), self.related.declared_names(at), self.related.tree(at))
        });
        self.indexes.borrow_mut().insert(file, Rc::clone(&built));
        built
    }

    /// The file that a specifier written in `from` names, when it is one of the files.
    pub(super) fn imported(&self, from: FileId, specifier: &str) -> Option<FileId> {
        let module = resolve(&directory_of(self.path(from)), specifier);
        self.modules.get(&module).copied()
    }

    /// Whether a `with` statement or an `eval` call lets names the scopes miss reach the file.
    pub(super) fn open(&self, file: FileId) -> bool {
        self.index(file).scopes.scopes().iter().any(|scope| scope.open)
    }

    /// The node that holds `node`, or none for the root.
    pub(super) fn parent(&self, file: FileId, node: &SyntaxNode) -> Option<&'a SyntaxNode> {
        self.index(file).parents.get(&address(node)).copied()
    }

    /// The identifier token that starts at the span, such as the name a binding declares.
    pub(super) fn name_at(&self, file: FileId, span: Span) -> Option<&'a SyntaxNode> {
        self.index(file).names.get(&span.start_offset()).copied()
    }

    /// The binding that a name token resolves to, or none when no scope declares it.
    pub(super) fn binding_of(&self, file: FileId, token: &SyntaxNode) -> Option<Binding> {
        let index = self.index(file);
        let position = *index.references.get(&token.span.start_offset())?;
        index.scopes.references()[position].resolved.clone()
    }

    /// The bindings of the file.
    pub(super) fn bindings(&self, file: FileId) -> Vec<Binding> {
        self.index(file).scopes.bindings().into_iter().cloned().collect()
    }

    /// Whether an `export` keyword or statement holds the declaration at `node`.
    pub(super) fn exported(&self, file: FileId, node: &'a SyntaxNode) -> bool {
        let mut current = Some(node);
        while let Some(candidate) = current.filter(|candidate| candidate.kind != "program") {
            if candidate.kind == "exportStatement" || starts_with_export(candidate) {
                return true;
            }
            current = self.parent(file, candidate);
        }
        false
    }
}

fn starts_with_export(node: &SyntaxNode) -> bool {
    node.children
        .first()
        .is_some_and(|first| first.children.is_empty() && text(first) == EXPORT)
}

fn address(node: &SyntaxNode) -> usize {
    std::ptr::from_ref(node).addr()
}

fn index_of<'a>(path: &str, language: AnalysisLanguage, declared: BTreeSet<String>, root: &'a SyntaxNode) -> Index<'a> {
    let analysis = NodeScopes::new(Arc::new(|_: &BTreeSet<String>| BTreeSet::new()));
    let scopes = analysis.analyze_declaring(path, language, declared, root);
    let mut references = HashMap::new();
    for (position, reference) in scopes.references().iter().enumerate() {
        references.entry(reference.span.start_offset()).or_insert(position);
    }
    let mut index = Index {
        scopes,
        parents: HashMap::new(),
        names: HashMap::new(),
        references,
    };
    walk(root, &mut index);
    index
}

fn walk<'a>(node: &'a SyntaxNode, index: &mut Index<'a>) {
    if node.kind == IDENTIFIER {
        index.names.insert(node.span.start_offset(), node);
    }
    for child in &node.children {
        index.parents.insert(address(child), node);
        walk(child, index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult};
    use ward_analysis_engine::domain::check::RelatedFile;

    /// Counts the files it parses into one leaf.
    #[derive(Default)]
    struct Counting(AtomicUsize);

    impl LanguageFrontend for Counting {
        fn parse(&self, _: &SourceUnit) -> ParseResult {
            self.0.fetch_add(1, Ordering::Relaxed);
            ParseResult { tree: SyntaxNode::leaf("program", Span::NOWHERE), diagnostics: Vec::new() }
        }
    }

    #[test]
    fn a_related_file_is_parsed_when_it_is_first_indexed() {
        let unit = |path| SourceUnit::new(path, AnalysisLanguage::TypeScript, "").expect("unit");
        let frontend = Arc::new(Counting::default());
        let related: RelatedFiles = std::iter::once(Arc::new(RelatedFile::new(unit("src/b.ts"), frontend.clone()))).collect();
        let (own, root) = (unit("src/a.ts"), SyntaxNode::leaf("program", Span::NOWHERE));
        let files = Files::new(&own, &root, &related);
        let imported = files.imported(OWN, "./b").expect("the module of the related file");
        assert_eq!(files.path(imported), "src/b.ts");
        let _ = files.index(OWN);
        assert_eq!(frontend.0.load(Ordering::Relaxed), 0);
        let _ = (files.index(imported), files.index(imported));
        assert_eq!(frontend.0.load(Ordering::Relaxed), 1);
    }
}
