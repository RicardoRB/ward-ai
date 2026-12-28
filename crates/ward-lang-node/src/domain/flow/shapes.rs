//! The shapes of the expressions the sites read: calls and member writes (`NodeCallShapes`) and
//! strings built from parts (`NodeStringBuilds`).

use super::syntax::is_name;
use crate::domain::syntax::{first_of, parts, text};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{FlowName, FlowSite, FlowSiteKind, Span, SyntaxNode};
use ward_analysis_engine::domain::regex::Builtin;
use super::{BINARY_PARTS, INDEXED_PARTS, NEW_PARTS, PARENTHESIZED_PARTS};

static STRING_KEY: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("(['\"])([\\w$]+)\\1"));
static QUOTED: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("(['\"])([\\s\\S]*)\\1"));

/// A flow site of `kind` with no receiver type and no annotations.
pub(super) fn plain_site(
    kind: FlowSiteKind,
    name: impl Into<FlowName>,
    qualifier: impl Into<FlowName>,
    arguments: Vec<Span>,
    span: Span,
) -> FlowSite {
    FlowSite {
        kind,
        name: name.into(),
        qualifier: qualifier.into(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: arguments.into(),
        span,
    }
}

/// A dotted name: a member name with a member token before it.
pub(super) fn is_member(inner: &[&SyntaxNode]) -> bool {
    if inner.len() < BINARY_PARTS {
        return false;
    }
    let tokens: String = inner[1..inner.len() - 1]
        .iter()
        .map(|part| text(part))
        .collect();
    matches!(tokens.as_str(), "." | "?.") && is_name(&inner[inner.len() - 1].kind)
}

/// The property of an assignment target: the name of `a.b`, or the key of `a['b']`.
pub(super) fn written_name(target: &[&SyntaxNode]) -> Option<String> {
    if is_member(target) {
        return Some(text(target[target.len() - 1]));
    }
    if target.len() != INDEXED_PARTS || text(target[1]) != "[" || text(target[3]) != "]" {
        return None;
    }
    STRING_KEY
        .whole_captures(&text(target[2]))
        .map(|key| key.text(2).to_owned())
}

/// Whether the parts are `new X(arguments)`.
pub(super) fn is_new(inner: &[&SyntaxNode]) -> bool {
    inner.len() == NEW_PARTS && text(inner[0]) == "new" && inner[2].kind == "arguments"
}

/// Whether a node is a parenthesized list, which the grammar gives a call in an initializer.
pub(super) fn is_parenthesized_list(node: &SyntaxNode) -> bool {
    let inner = parts(node);
    inner.len() >= 2 && text(inner[0]) == "(" && text(inner[inner.len() - 1]) == ")"
}

/// The values of a parenthesized list.
pub(super) fn parenthesized_values(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    first_of(&parts(node), "expressionSequence").map_or_else(Vec::new, |sequence| {
        sequence
            .children
            .iter()
            .filter(|child| !child.children.is_empty())
            .collect()
    })
}

/// The argument nodes of a call, directly under the arguments or in an argument list.
pub(super) fn argument_values(arguments: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut values = Vec::new();
    collect_arguments(arguments, &mut values);
    values
}

fn collect_arguments<'t>(node: &'t SyntaxNode, values: &mut Vec<&'t SyntaxNode>) {
    for child in &node.children {
        if child.kind == "argument" {
            values.push(child);
        } else if child.kind == "argumentList" {
            collect_arguments(child, values);
        }
    }
}

/// The spans of `nodes`.
pub(super) fn spans(nodes: &[&SyntaxNode]) -> Vec<Span> {
    nodes.iter().map(|node| node.span).collect()
}

/// Whether the parts are a binary `+`.
pub(super) fn is_chain(inner: &[&SyntaxNode]) -> bool {
    inner.len() == BINARY_PARTS && text(inner[1]) == "+"
}

/// The operands of a chain of `+`; a parenthesized chain joins the outer one.
pub(super) fn operands(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let inner = parts(node);
    if is_chain(&inner) {
        let mut found = operands(inner[0]);
        found.extend(operands(inner[2]));
        return found;
    }
    if inner.len() == PARENTHESIZED_PARTS && text(inner[0]) == "(" && text(inner[2]) == ")" {
        return operands(inner[1]);
    }
    vec![node]
}

/// The text of a string literal, or of a template without substitutions, without its quotes.
pub(super) fn literal_text(operand: &SyntaxNode) -> Option<String> {
    let written = text(operand);
    if let Some(quoted) = QUOTED.whole_captures(&written) {
        return Some(quoted.text(2).to_owned());
    }
    let chars: Vec<char> = written.chars().collect();
    let template = chars.len() >= 2 && written.starts_with('`') && written.ends_with('`');
    (template && !written.contains("${")).then(|| chars[1..chars.len() - 1].iter().collect())
}

/// The literal receiver of a callee that is `literal.concat`.
pub(super) fn concat_receiver<'t>(callee: &[&'t SyntaxNode]) -> Option<&'t SyntaxNode> {
    (callee.len() == BINARY_PARTS
        && text(callee[1]) == "."
        && text(callee[2]) == "concat"
        && literal_text(callee[0]).is_some())
        .then(|| callee[0])
}

/// The template literal of a `singleExpression` that is one.
pub(super) fn template_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = parts(node);
    if inner.len() != 1 || inner[0].kind != "literal" {
        return None;
    }
    let children = &inner[0].children;
    (children.len() == 1 && children[0].kind == "templateStringLiteral").then(|| &children[0])
}

/// The substitution expressions of a template literal, in source order.
pub(super) fn substitutions(template: &SyntaxNode) -> Vec<&SyntaxNode> {
    template
        .children
        .iter()
        .filter_map(substitution_of)
        .collect()
}

/// The literal text of a template: its atoms that are not substitutions.
pub(super) fn template_text(template: &SyntaxNode) -> String {
    template
        .children
        .iter()
        .filter(|atom| atom.kind == "templateStringAtom" && substitution_of(atom).is_none())
        .map(text)
        .collect()
}

fn substitution_of(atom: &SyntaxNode) -> Option<&SyntaxNode> {
    atom.children
        .iter()
        .find(|child| child.kind == "singleExpression")
}
