//! The methods that a framework calls once an object is built, so that what they assign is set
//! before the object is used.
use super::Unit;
use super::model::{Method, Type};
use crate::domain::checks::jnodes::{imported, resolves};
use crate::domain::checks::scope::{foreign_annotation, library_annotation};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The annotations of a method that a container calls once the object is built.
const INJECTED: [&str; 6] = [
    "javax.annotation.PostConstruct",
    "jakarta.annotation.PostConstruct",
    "org.springframework.beans.factory.annotation.Autowired",
    "javax.inject.Inject",
    "jakarta.inject.Inject",
    "com.google.inject.Inject",
];
const FRAGMENT: [&str; 4] = ["onAttach", "onCreate", "onCreateView", "onViewCreated"];

/// A framework type and the methods that the framework calls on each of its objects first.
const LIFECYCLE: [(&str, &[&str]); 11] = [
    ("android.app.Activity", &["onCreate"]),
    ("android.app.Application", &["onCreate"]),
    ("android.app.Service", &["onCreate"]),
    ("android.content.ContentProvider", &["onCreate"]),
    ("android.view.View", &["onFinishInflate"]),
    ("android.app.Fragment", &FRAGMENT),
    ("androidx.fragment.app.Fragment", &FRAGMENT),
    ("javax.annotation.processing.Processor", &["init"]),
    ("javax.annotation.processing.AbstractProcessor", &["init"]),
    ("org.apache.flink.api.common.functions.RichFunction", &["open"]),
    ("org.apache.flink.api.common.functions.AbstractRichFunction", &["open"]),
];

/// The methods of `ty` that its container or framework calls once the object is built.
pub(super) fn called_after_construction<'t, 'a>(
    unit: &Unit<'_>,
    ty: &'t Type<'a>,
) -> Vec<&'t Method<'a>> {
    let supertypes = supertypes(unit, ty);
    let framework: Vec<&str> = LIFECYCLE
        .iter()
        .filter(|(base, _)| supertypes.iter().any(|name| name == base))
        .flat_map(|(_, names)| names.iter().copied())
        .collect();
    ty.methods
        .iter()
        .filter(|method| !method.constructor)
        .filter(|method| framework.contains(&method.name.as_str()) || injected(unit.root, method))
        .collect()
}

/// The supertypes of `ty`: those that typing knows, and, for a library that is not on the class
/// path, the framework types that its `extends` and `implements` clauses name.
fn supertypes(unit: &Unit<'_>, ty: &Type<'_>) -> Vec<String> {
    let members = unit.facts.at(&ty.node.span).members.as_ref();
    let mut names: Vec<String> = members
        .map(|members| members.ancestors.iter().map(|a| a.name.clone()).collect())
        .unwrap_or_default();
    let imports = imported(unit.root);
    for written in written_supertypes(ty.node) {
        names.extend(
            LIFECYCLE
                .iter()
                .map(|(base, _)| *base)
                .filter(|base| {
                    let simple = base.rsplit('.').next().unwrap_or(base);
                    written == *base || written == simple && resolves(&imports, simple, base)
                })
                .map(str::to_owned),
        );
    }
    names
}

/// The names that the declaration writes after `extends` and `implements`, without type arguments.
fn written_supertypes(node: &SyntaxNode) -> Vec<String> {
    node.children
        .iter()
        .filter(|child| child.kind == "typeType" || child.kind == "typeList")
        .flat_map(|child| visits(child, &|kind| kind == "classOrInterfaceType"))
        .map(|visit| super::syntax::base_name(visit.node))
        .collect()
}

/// Whether a container calls the method as part of building the object.
fn injected(root: &SyntaxNode, method: &Method<'_>) -> bool {
    method.notes.nodes.iter().any(|note| injects(root, note, &INJECTED))
}

/// Whether `note` is one of the `known` annotations of a container and guarantees the call or the
/// value: an optional injection, `required = false`, may leave either out.
pub(super) fn injects(root: &SyntaxNode, note: &SyntaxNode, known: &[&str]) -> bool {
    let written = text(note);
    let name = super::syntax::simple_name(note);
    known.iter().any(|known| known.rsplit('.').next() == Some(name.as_str()))
        && library_annotation(root, note, known)
        && !foreign_annotation(root, &written) && !written.contains("required=false")
}
