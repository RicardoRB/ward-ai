//! The finders of calls and annotations that a rule forbids by name: the unqualified calls of
//! `print` and `println`, and the Java annotations that Kotlin replaces.
use super::{Options, child, declared, imported, operand};
use ward_analysis_api::domain::ir::{Certainty, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const POSTFIX: &str = "postfixUnaryExpression";
const OPERATION: &str = "postfixUnaryOperation";

/// The call without a receiver that `postfix` makes, as its name.
fn plain_call(postfix: &SyntaxNode) -> Option<String> {
    let [head, operation, ..] = postfix.children.as_slice() else { return None };
    let name = operand(head);
    let called = operation.kind == OPERATION && child(operation, "callSuffix").is_some();
    (name.kind == "simpleIdentifier" && called).then(|| text(name))
}

/// A call of a forbidden function by its plain name, as `println(x)`. The call is certain when the
/// file declares and imports nothing of that name and no class that could inherit a member of it
/// holds the call; otherwise the name may belong to another function, and the finding is low.
#[must_use]
pub fn forbidden_method_call(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let shadowed = declared(root, &["functionDeclaration"]);
    let imports = imported(root);
    visits(root, &|kind| kind == POSTFIX)
        .into_iter()
        .filter(|visit| visit.parent().is_none_or(|parent| parent.kind != OPERATION))
        .filter_map(|visit| {
            let name = plain_call(visit.node).filter(|name| options.names.contains(name))?;
            let imported = imports.iter().any(|path| path.rsplit('.').next() == Some(name.as_str()));
            let inherits = visit
                .ancestors
                .iter()
                .any(|ancestor| ancestor.kind == "classDeclaration" && child(ancestor, "delegationSpecifiers").is_some());
            let certainty = if shadowed.contains(&name) || imported || inherits { Certainty::Low } else { Certainty::High };
            Some(RuleMatch::at(visit.node.span, options.say(&name)).with_certainty(certainty))
        })
        .collect()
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
