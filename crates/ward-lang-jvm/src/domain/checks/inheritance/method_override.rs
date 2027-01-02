//! A method that overrides a method with one of the given annotations, when it does not carry one
//! of the annotations that the override needs or, if asked, does not call `super` by the same
//! name. A method whose overridden method is unknown is never reported.
use crate::domain::checks::finder_checks::TypedFind;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const METHOD: &str = "methodDeclaration";

/// What a reported method meets.
#[derive(Debug, Clone, Default)]
pub struct Criteria {
    /// Qualified names of annotations, one of which an overridden method has.
    pub overridden_annotations: BTreeSet<String>,
    /// Qualified names of annotations, one of which the method needs; empty for none.
    pub required_annotations: BTreeSet<String>,
    /// Whether the method must call `super.name(`.
    pub require_super_call: bool,
}

/// What the check reads: the methods, their overrides and annotations.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[METHOD], &[FactKind::Overrides, FactKind::Annotations])
}

/// The finder of a method-override check.
pub fn finder(criteria: Criteria) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == METHOD)
            .iter()
            .filter(|visit| reported(&criteria, visit.node, types))
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn reported(criteria: &Criteria, method: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let facts = types.at(&method.span);
    let annotated = facts.more.overrides.iter().any(|target| {
        target
            .annotations
            .iter()
            .any(|note| criteria.overridden_annotations.contains(note))
    });
    let lacks_annotation = !criteria.required_annotations.is_empty()
        && !facts
            .annotations
            .iter()
            .any(|note| criteria.required_annotations.contains(note));
    annotated && (lacks_annotation || (criteria.require_super_call && !calls_super(method)))
}

fn calls_super(method: &SyntaxNode) -> bool {
    let name = method
        .children
        .iter()
        .find(|child| child.kind == "identifier")
        .map(text)
        .unwrap_or_default();
    !name.is_empty() && text(method).contains(&format!("super.{name}("))
}

/// A method that overrides one whose last parameter is variable arity where its own is not, or the
/// other way round. A method whose overridden method is unknown is never reported.
pub fn varargs_mismatch() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == METHOD)
            .iter()
            .filter(|visit| {
                let own = declares_varargs(visit.node);
                types.at(&visit.node.span).more.overrides.iter().any(|target| target.is_varargs != own)
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn declares_varargs(method: &SyntaxNode) -> bool {
    method
        .children
        .iter()
        .find(|child| child.kind == "formalParameters")
        .is_some_and(|list| {
            visits(list, &|kind| kind == "formalParameter")
                .iter()
                .any(|visit| visit.node.children.iter().any(|c| c.kind == "'...'"))
        })
}
