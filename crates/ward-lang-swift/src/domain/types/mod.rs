//! The type facts of Swift files, as `SwiftTypeFacts` gives them: the type of a type syntax, a
//! binding or a constructor call, and the shape of a declared or named type, from the types every
//! file of the project declares.
mod index;
mod refs;
mod syntax;

use crate::domain::dependency::SwiftProjectLayout;
use index::Index;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use syntax::{Visit, is_chained, is_type_declaration, name_of, qualify};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{ProjectContext, TypeFacts};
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
    trees: BTreeMap<String, SyntaxNode>,
}

impl SwiftTypeFacts {
    /// The facts of a project whose layout `layout_of` reads; they know no file yet.
    #[must_use]
    pub fn new(layout_of: LayoutReader) -> Self {
        Self { layout_of, project: None }
    }

    /// The facts of the files `trees` by path, under `layout`.
    #[must_use]
    pub fn of(layout: SwiftProjectLayout, trees: BTreeMap<String, SyntaxNode>) -> Self {
        let reader: LayoutReader = Arc::new(|_| SwiftProjectLayout::default());
        let index = Index::build(layout, &trees);
        Self { layout_of: reader, project: Some(Project { index, trees }) }
    }
}

impl TypeFacts for SwiftTypeFacts {
    fn facts_of(&self, unit: &SourceUnit, spans: &[Span], kinds: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
        let Some(project) = &self.project else {
            return Arc::new(UnitTypeFacts::default());
        };
        let (true, Some(tree)) = (project.index.has(unit.path()), project.trees.get(unit.path())) else {
            return Arc::new(UnitTypeFacts::default());
        };
        let wanted: BTreeSet<String> = spans.iter().map(UnitTypeFacts::key).collect();
        let mut answers: HashMap<String, SpanFacts> = HashMap::new();
        for visit in syntax::visits(tree) {
            let key = UnitTypeFacts::key(&visit.node.span);
            if wanted.contains(&key) && !visit.in_extension && !answers.contains_key(&key) {
                let ty = if kinds.contains(&FactKind::Type) { type_at(&project.index, unit.path(), &visit) } else { None };
                let shape = if kinds.contains(&FactKind::Shape) { shape_at(&project.index, unit.path(), &visit) } else { None };
                if ty.is_some() || shape.is_some() {
                    answers.insert(key, SpanFacts { ty, shape, ..SpanFacts::default() });
                }
            }
        }
        Arc::new(UnitTypeFacts::new(answers.into_iter().collect()))
    }

    fn answers_spans_alone(&self) -> bool {
        true
    }

    fn for_project(&self, project: &ProjectContext) -> Option<Arc<dyn TypeFacts>> {
        let trees: BTreeMap<String, SyntaxNode> = project
            .units
            .iter()
            .filter(|unit| unit.language() == AnalysisLanguage::Swift)
            .map(|unit| (unit.path().to_owned(), project.frontend.parse(unit).tree))
            .collect();
        log::debug!("event=swift-types files={} parsed={}", trees.len(), trees.len());
        Some(Arc::new(Self::of((self.layout_of)(&project.files), trees)))
    }

    fn project_digest(&self) -> String {
        self.project.as_ref().map(|project| format!("{:?}", project.index)).unwrap_or_default()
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
