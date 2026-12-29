//! The finders of calls and annotations that a rule forbids by name: the unqualified calls of
//! `print` and `println`, and the Java annotations that Kotlin replaces.
use super::callee::Args;
use super::visibility::{Callee, File};
use super::{Options, child, imported, operand};
use crate::domain::checks::support::{Hit, TypedHitCheck, TypedHitFind};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

const POSTFIX: &str = "postfixUnaryExpression";
const OPERATION: &str = "postfixUnaryOperation";

/// The call without a receiver that `postfix` makes, as its name and its arguments.
fn plain_call(postfix: &SyntaxNode) -> Option<(String, Args)> {
    let [head, operation, ..] = postfix.children.as_slice() else { return None };
    let name = operand(head);
    let suffix = (operation.kind == OPERATION).then(|| child(operation, "callSuffix")).flatten()?;
    (name.kind == "simpleIdentifier").then(|| (text(name), Args::of(suffix)))
}

/// Whether the name of a call reaches the function of that name of `kotlin.io`: nothing nearer
/// has it, or the file imports exactly that function.
fn reaches_the_standard_output(file: &File<'_>, name: &str, args: &Args, ancestors: &[&SyntaxNode]) -> bool {
    match file.resolve(name, args, ancestors) {
        Callee::Free => true,
        Callee::Imported(path) => path == format!("kotlin.io.{name}"),
        Callee::Declared(_) | Callee::Value | Callee::Hidden => false,
    }
}

/// A call of a forbidden function by its plain name, as `println(x)`, when it is the one of the
/// standard library: the file declares nothing of that name that the call can see, no import
/// gives the name to another, and no enclosing class or implicit receiver may have it.
#[must_use]
pub fn forbidden_method_call(names: BTreeSet<String>, message: String) -> TypedHitCheck {
    let need = FactNeed::of(&["classDeclaration", "userType", POSTFIX, "atomicExpression"], &[FactKind::Members, FactKind::Shape]);
    let find: TypedHitFind = Box::new(move |root, types| {
        let file = File::new(root, types);
        visits(root, &|kind| kind == POSTFIX)
            .into_iter()
            .filter(|visit| visit.parent().is_none_or(|parent| parent.kind != OPERATION))
            .filter_map(|visit| {
                let (name, args) = plain_call(visit.node).filter(|(name, _)| names.contains(name))?;
                reaches_the_standard_output(&file, &name, &args, &visit.ancestors).then(|| Hit::with(visit.node.span, name))
            })
            .collect()
    });
    TypedHitCheck::new(message, need, find)
}

/// The name of an annotation as written, without the `@`, the use-site target and the arguments.
fn annotation_name(annotation: &SyntaxNode) -> String {
    annotation
        .children
        .iter()
        .filter(|part| !matches!(part.kind.as_str(), "valueArguments" | "annotationUseSiteTarget" | "':'"))
        .map(text)
        .collect::<String>()
        .trim_start_matches('@')
        .to_owned()
}

/// An annotation named in the list, written in full or by the simple name its import gives.
#[must_use]
pub fn forbidden_annotation(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let imports = imported(root);
    visits(root, &|kind| kind == "annotation")
        .into_iter()
        .filter_map(|visit| {
            let name = annotation_name(visit.node);
            let forbidden = options.names.iter().any(|full| {
                *full == name || (!name.contains('.') && full.rsplit('.').next() == Some(name.as_str()) && imports.contains(full))
            });
            forbidden.then(|| RuleMatch::at(visit.node.span, options.say(&name)))
        })
        .collect()
}
