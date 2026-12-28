//! The type facts of Swift files, as `SwiftTypeFacts` gives them: the type of a type syntax, a
//! binding or a constructor call, and the shape of a declared or named type, from the types every
//! file of the project declares.
mod declared;
mod index;
mod refs;
mod syntax;

use crate::domain::dependency::SwiftProjectLayout;
use declared::Declarations;
use index::Index;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use syntax::{Visit, is_chained, is_type_declaration, name_of, qualify};
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisCache, LanguageFrontend, ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, SpanFacts, TypeRef, TypeShape, UnitTypeFacts};

/// Reads the targets of a project from its manifest files by path.
pub type LayoutReader = Arc<dyn Fn(&BTreeMap<String, String>) -> SwiftProjectLayout + Send + Sync>;

/// The Swift type facts: none until [`TypeFacts::for_project`] gives the project.
pub struct SwiftTypeFacts {
    layout_of: LayoutReader,
    project: Option<Project>,
}

struct Project {
    index: Index,
    /// Parses a file when its facts are asked for: the trees of a project are not kept.
    frontend: Arc<dyn LanguageFrontend>,
}

impl SwiftTypeFacts {
    /// The facts of a project whose layout `layout_of` reads; they know no file yet.
    #[must_use]
    pub fn new(layout_of: LayoutReader) -> Self {
        Self { layout_of, project: None }
    }

    /// The facts of the Swift files among `units`, which `frontend` parses, under `layout`.
    #[must_use]
    pub fn of(layout: SwiftProjectLayout, units: &[SourceUnit], frontend: Arc<dyn LanguageFrontend>) -> Self {
        Self::of_files(layout, &ProjectContext::new(units.to_vec(), BTreeMap::new(), frontend, Arc::new(WorkLimit::serial())))
    }

    fn of_files(layout: SwiftProjectLayout, project: &ProjectContext) -> Self {
        let reader: LayoutReader = Arc::new(|_| SwiftProjectLayout::default());
        let index = Index::build(layout, declarations(project));
        Self { layout_of: reader, project: Some(Project { index, frontend: Arc::clone(&project.frontend) }) }
    }
}

/// What each Swift file of `project` declares, by path: read from the cache of the run for the files
/// whose text it knows, and from the tree of the others, which are parsed on the threads of the run.
fn declarations(project: &ProjectContext) -> BTreeMap<String, Declarations> {
    let units: Vec<&SourceUnit> = project.units.iter().filter(|unit| unit.language() == AnalysisLanguage::Swift).collect();
    let read = project.limit.map(&units, |unit| declarations_of(unit, project));
    let parsed = read.iter().filter(|(_, cached)| !cached).count();
    log::debug!("event=swift-types files={} parsed={parsed} cached={}", units.len(), units.len() - parsed);
    units.iter().map(|unit| unit.path().to_owned()).zip(read.into_iter().map(|(declared, _)| declared)).collect()
}

/// What `unit` declares, and whether the cache supplied it. A file that does not parse is read again
/// in every run.
fn declarations_of(unit: &SourceUnit, project: &ProjectContext) -> (Declarations, bool) {
    let stored: Option<(&Arc<dyn AnalysisCache>, String)> = project.cache.as_ref().map(|cache| (cache, stored_key(unit)));
    let known = stored.as_ref().and_then(|(cache, key)| cache.read(key)).and_then(|text| Declarations::decode(&text));
    if let Some(known) = known {
        return (known, true);
    }
    let parsed = project.frontend.parse(unit);
    let declared = Declarations::read(&parsed.tree);
    if let Some((cache, key)) = stored.filter(|_| parsed.diagnostics.is_empty()) {
        cache.write(&key, &declared.encode());
    }
    (declared, false)
}

/// The key of the declarations of `unit`: the release that read them and the text of the file.
fn stored_key(unit: &SourceUnit) -> String {
    sha256(&format!("swift-declarations;{};{}", env!("CARGO_PKG_VERSION"), unit.text()))
}

impl SwiftTypeFacts {
    /// The project, when there is anything to work out for `unit`.
    fn asked(&self, unit: &SourceUnit, spans: &[Span]) -> Option<&Project> {
        self.project.as_ref().filter(|project| !spans.is_empty() && project.index.has(unit.path()))
    }

    /// The facts of `kinds` for `spans` of `unit`, read from its `tree`.
    fn read_tree(project: &Project, unit: &SourceUnit, tree: &SyntaxNode, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let wanted: BTreeSet<String> = spans.iter().map(UnitTypeFacts::key).collect();
        let mut answers: HashMap<String, SpanFacts> = HashMap::new();
        for visit in syntax::visits(tree) {
            let key = UnitTypeFacts::key(&visit.node.span);
            if wanted.contains(&key) && !visit.in_extension && !answers.contains_key(&key) {
                let ty = if kinds.contains(&FactKind::Type) { type_at(&project.index, unit.path(), &visit) } else { None };
                let shape = if kinds.contains(&FactKind::Shape) { shape_at(&project.index, unit.path(), &visit) } else { None };
                if ty.is_some() || shape.is_some() {
                    answers.insert(key, SpanFacts { ty, shape: shape.map(Box::new), ..SpanFacts::default() });
                }
            }
        }
        Arc::new(UnitTypeFacts::new(answers.into_iter().collect()))
    }
}

impl TypeFacts for SwiftTypeFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(project) = self.asked(unit, spans) else { return Arc::default() };
        Self::read_tree(project, unit, &project.frontend.parse(unit).tree, spans, kinds)
    }

    fn facts_in(&self, unit: &SourceUnit, tree: &SyntaxNode, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(project) = self.asked(unit, spans) else { return Arc::default() };
        Self::read_tree(project, unit, tree, spans, kinds)
    }

    fn answers_spans_alone(&self) -> bool {
        true
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        Some(Arc::new(Self::of_files((self.layout_of)(&project.files), project)))
    }

    fn unit_digest(&self, unit: &SourceUnit) -> String {
        let read = self.project.as_ref().map(|project| project.index.reads_of(unit.path())).unwrap_or_default();
        if read.is_empty() { read } else { sha256(&read) }
    }
}

fn type_at(index: &Index, file: &str, visit: &Visit<'_>) -> Option<TypeRef> {
    let node = visit.node;
    match node.kind.as_str() {
        syntax::TYPE_IDENTIFIER if is_chained(visit) => None,
        syntax::TYPE_IDENTIFIER | "type_" | "array_type" => refs::type_of(index, node, file, &visit.scope),
        "pattern_initializer" => refs::binding_type(index, node, file, &visit.scope),
        "postfix_expression" => refs::constructor_type(index, node, file, &visit.scope),
        _ => None,
    }
}

fn shape_at(index: &Index, file: &str, visit: &Visit<'_>) -> Option<TypeShape> {
    let node = visit.node;
    if is_type_declaration(&node.kind) {
        let qualified = qualify(&visit.scope, &name_of(node)?);
        return index.declared_at(file, &qualified).map(|decl| index.shape_of(decl));
    }
    if node.kind == syntax::TYPE_IDENTIFIER && !is_chained(visit) {
        return index.resolve(file, &visit.scope, &syntax::path_of(node)).map(|decl| index.shape_of(decl));
    }
    None
}
