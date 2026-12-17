//! The finders that read array literals: `arrayOf` calls and the `[...]` of annotations.
use super::{Options, operand};
use ward_analysis_engine::domain::check::leaf_text;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::RuleMatch;

const NEWLINE: &str = "NL";
const ARRAY_FUNCTIONS: [&str; 9] = [
    "arrayOf",
    "intArrayOf",
    "longArrayOf",
    "shortArrayOf",
    "byteArrayOf",
    "doubleArrayOf",
    "floatArrayOf",
    "charArrayOf",
    "booleanArrayOf",
];

/// A literal that lists elements, closes on a line after the last one, and has no comma after it.
#[must_use]
pub fn array_trailing_comma(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| matches!(kind, "valueArguments" | "collectionLiteral")) {
        let list = visit.node;
        if list.kind == "valueArguments" && !is_array_call(&visit.ancestors) {
            continue;
        }
        let items: Vec<&SyntaxNode> = list.children.iter().filter(|c| c.kind != NEWLINE).collect();
        let [.., last, closing] = items.as_slice() else { continue };
        let has_elements = list.children.iter().any(|c| c.kind != NEWLINE && !is_punctuation(c));
        if has_elements && leaf_text(last) != "," && closing.span.start_line() > last.span.end_line() {
            found.push(RuleMatch::at(last.span, options.say("")));
        }
    }
    found
}

fn is_punctuation(node: &SyntaxNode) -> bool {
    matches!(leaf_text(node), "(" | "[" | ")" | "]" | ",")
}

/// Whether the arguments belong to a call of one of the array functions.
fn is_array_call(ancestors: &[&SyntaxNode]) -> bool {
    let [.., callee, operation, suffix] = ancestors else { return false };
    suffix.kind == "callSuffix"
        && operation.kind == "postfixUnaryOperation"
        && callee.kind == "postfixUnaryExpression"
        && callee.children.first().map(operand).is_some_and(|name| {
            name.kind == "simpleIdentifier" && name.children.first().is_some_and(|t| ARRAY_FUNCTIONS.contains(&leaf_text(t)))
        })
}
