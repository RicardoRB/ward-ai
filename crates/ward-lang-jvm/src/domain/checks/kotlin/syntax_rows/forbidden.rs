//! The finders of calls and annotations that a rule forbids by name: the unqualified calls of
//! `print` and `println`, and the Java annotations that Kotlin replaces.
use super::callee::Args;
use super::visibility::{Callee, File, Lookup};
use super::{Options, child, imported, operand};
use crate::domain::checks::finder_checks::{Hit, TypedHitCheck, TypedHitFind};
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

/// Whether `callee` is the function of that name of `kotlin.io`: nothing nearer has it, or the
/// file imports exactly that function.
fn is_standard_output(callee: &Callee, name: &str) -> bool {
    match callee {
        Callee::Free => true,
        Callee::Imported(path) => *path == format!("kotlin.io.{name}"),
        Callee::Declared(_) | Callee::Value | Callee::Hidden => false,
    }
}

/// The finding for a call of `name` at `node` that reaches the standard output: a low one when
/// only a written extension receiver that nothing describes might have the name instead, in a run
/// that has type facts.
fn standard_output_call<'a>(file: &File<'a>, name: String, args: &Args, node: &SyntaxNode, ancestors: &[&'a SyntaxNode]) -> Option<Hit> {
    let callee = file.resolve(&name, args, ancestors);
    if is_standard_output(&callee, &name) {
        return Some(Hit::with(node.span, name));
    }
    let past_unread = Lookup { name: &name, args, past_unread: true };
    // Without a JDK a run has no facts at all, and nothing tells an unread receiver apart.
    let unread = !file.types.is_empty() && matches!(callee, Callee::Hidden) && is_standard_output(&file.reached(&past_unread, ancestors), &name);
    unread.then(|| Hit::with(node.span, name).low())
}

/// A call of a forbidden function by its plain name, as `println(x)`, when it is the one of the
/// standard library: the file declares nothing of that name that the call can see, no import
/// gives the name to another, and no enclosing class or implicit receiver may have it. Where only
/// the written receiver of an extension is unread, the finding has low certainty.
#[must_use]
pub fn forbidden_method_call(names: BTreeSet<String>, message: String) -> TypedHitCheck {
    let need = FactNeed::of(&["classDeclaration", "userType", POSTFIX, "atomicExpression"], &[FactKind::Members]);
    let find: TypedHitFind = Box::new(move |root, types| {
        let file = File::new(root, types);
        visits(root, &|kind| kind == POSTFIX)
            .into_iter()
            .filter(|visit| visit.parent().is_none_or(|parent| parent.kind != OPERATION))
            .filter_map(|visit| {
                let (name, args) = plain_call(visit.node).filter(|(name, _)| names.contains(name))?;
                standard_output_call(&file, name, &args, visit.node, &visit.ancestors)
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
