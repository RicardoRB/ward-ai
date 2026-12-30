//! What the rules on library calls share: the calls of the form `receiver.Name(arguments)` of a
//! tree, their arguments as expressions, and the type the facts give an expression. Nothing here
//! decides: a rule asks the type of the receiver and reports only when it is known.

use crate::domain::syntax::text;
use ward_analysis_api::domain::ir::SyntaxNode;
use crate::domain::syntax::{child, has_token};
use ward_analysis_api::domain::types::{CallTarget, TypeRef, UnitTypeFacts};

/// The node kinds that only wrap the expression they hold.
const WRAPPERS: [&str; 11] = [
    "expression",
    "non_assignment_expression",
    "conditional_expression",
    "operator_expression",
    "shift_expression",
    "range_expression",
    "unary_expression",
    "primary_expression",
    "argument_value",
    "constant_expression",
    "statement_expression",
];

/// The node kinds the typed library rules ask facts for.
pub(super) const FACT_KINDS: &[&str] = &["primary_expression", "argument_value"];

/// The expression under the wrapper nodes of `node`.
pub(super) fn core(node: &SyntaxNode) -> &SyntaxNode {
    match node.children.as_slice() {
        [only] if WRAPPERS.contains(&node.kind.as_str()) || node.kind == "argument" => core(only),
        _ => node,
    }
}

/// A call `receiver.name(arguments)`, with plain positional arguments only.
pub(super) struct MemberCall<'a> {
    pub node: &'a SyntaxNode,
    pub receiver: &'a SyntaxNode,
    pub name: String,
    /// The arguments, each as the `argument_value` node.
    pub args: Vec<&'a SyntaxNode>,
}

/// Every call of the tree whose callee is `receiver.name` and whose arguments are all positional
/// values: one with a name, `ref`, `out` or `in` is left out.
pub(super) fn member_calls(root: &SyntaxNode) -> Vec<MemberCall<'_>> {
    let mut found = Vec::new();
    collect(root, &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, found: &mut Vec<MemberCall<'a>>) {
    if let Some(call) = as_call(node) {
        found.push(call);
    }
    node.children.iter().for_each(|c| collect(c, found));
}

pub(super) fn as_call(node: &SyntaxNode) -> Option<MemberCall<'_>> {
    let (callee, args) = call_parts(node)?;
    let [receiver, dot, name] = callee.children.as_slice() else { return None };
    if callee.kind != "primary_expression" || text(dot) != "." || name.kind != "identifier" {
        return None;
    }
    Some(MemberCall { node, receiver, name: text(name), args })
}

/// Every call written `receiver?.name(arguments)`, with plain positional arguments only.
pub(super) fn conditional_calls(root: &SyntaxNode) -> Vec<MemberCall<'_>> {
    let mut found = as_conditional_call(root).into_iter().collect::<Vec<_>>();
    found.extend(root.children.iter().flat_map(conditional_calls));
    found
}

fn as_conditional_call(node: &SyntaxNode) -> Option<MemberCall<'_>> {
    let [receiver, question, dot, name, access, ..] = node.children.as_slice() else { return None };
    if node.kind != "primary_expression" || text(question) != "?" || text(dot) != "." || access.kind != "dependent_access" {
        return None;
    }
    let args = positional(&access.children)?;
    Some(MemberCall { node, receiver, name: text(name), args })
}

/// The callee of the call `node` and its arguments, when they are all plain positional values.
pub(super) fn call_parts(node: &SyntaxNode) -> Option<(&SyntaxNode, Vec<&SyntaxNode>)> {
    if node.kind != "primary_expression" {
        return None;
    }
    let [callee, rest @ ..] = node.children.as_slice() else { return None };
    Some((callee, positional(rest)?))
}

/// The arguments of `(a, b)`, the parentheses included in `list`.
pub(super) fn positional(list: &[SyntaxNode]) -> Option<Vec<&SyntaxNode>> {
    let [open, rest @ ..] = list else { return None };
    if text(open) != "(" {
        return None;
    }
    match rest {
        [close] if text(close) == ")" => Some(Vec::new()),
        [list, close] if list.kind == "argument_list" && text(close) == ")" => list
            .children
            .iter()
            .filter(|c| c.kind == "argument")
            .map(|argument| match argument.children.as_slice() {
                [value] if value.kind == "argument_value" => Some(value),
                _ => None,
            })
            .collect::<Option<Vec<_>>>(),
        _ => None,
    }
}

/// The type the facts give the expression `node`, when it is known.
pub(super) fn type_of<'t>(types: &'t UnitTypeFacts, node: &SyntaxNode) -> Option<&'t TypeRef> {
    types.type_of(&node.span)
}

/// Whether the type is the library type `name` with no array dimension.
pub(super) fn is_type(ty: Option<&TypeRef>, name: &str) -> bool {
    ty.is_some_and(|t| t.name == name && t.array_depth == 0)
}

/// The text of the string literal `node` holds, without its quotes, when it is a plain one.
pub(super) fn string_literal(node: &SyntaxNode) -> Option<String> {
    let inner = core(node);
    if inner.kind != "literal" {
        return None;
    }
    let raw = text(inner);
    let body = raw.strip_prefix('@').unwrap_or(&raw);
    let body = body.strip_prefix('"')?.strip_suffix('"')?;
    (!body.starts_with('"')).then(|| body.to_owned())
}

/// Whether `node` is an interpolated string with at least one hole.
pub(super) fn interpolation_with_holes(node: &SyntaxNode) -> bool {
    let inner = core(node);
    inner.kind.starts_with("interpolated_") && has_hole(inner)
}

fn has_hole(node: &SyntaxNode) -> bool {
    node.children.iter().any(|c| (c.children.is_empty() && text(c) == "{") || (c.kind.starts_with("interpolated_") && has_hole(c)))
}

/// Whether the expression is written as a string: a literal, an interpolation or a `+` of them.
pub(super) fn is_stringish(node: &SyntaxNode) -> bool {
    let inner = core(node);
    match inner.children.as_slice() {
        [left, plus, right] if text(plus) == "+" => is_stringish(left) || is_stringish(right),
        _ => string_literal(inner).is_some() || inner.kind.starts_with("interpolated_"),
    }
}

/// A key that is a name, a literal or a chain of members: reading it twice gives the same value.
pub(super) fn stable_key(key: &SyntaxNode) -> bool {
    let inner = core(key);
    match inner.kind.as_str() {
        "simple_name" | "literal" => true,
        _ => matches!(inner.children.as_slice(), [receiver, dot, _] if text(dot) == "." && stable_key(receiver)),
    }
}

/// The method the call `node` resolves to, when its declaring type is the library type `declaring`.
pub(super) fn call_of<'t>(types: &'t UnitTypeFacts, node: &SyntaxNode, declaring: &str) -> Option<&'t CallTarget> {
    types.call_target(&node.span).filter(|t| t.declaring_type.as_ref().is_some_and(|d| d.name == declaring && d.array_depth == 0))
}

/// The condition and the branch of an `if` that has no `else`.
pub(super) fn plain_if(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    if node.kind != "if_statement" || has_token(node, "else") {
        return None;
    }
    let condition = child(node, "boolean_expression")?.children.first()?;
    Some((core(condition), child(node, "embedded_statement")?))
}

/// The operand of `!operand`.
pub(super) fn negated(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.children.as_slice() {
        [op, operand] if node.kind == "unary_expression" && op.kind == "logical_negation_operator" => Some(core(operand)),
        _ => None,
    }
}

/// The expression of the one statement a branch holds, with or without braces.
pub(super) fn sole_expression(branch: &SyntaxNode) -> Option<&SyntaxNode> {
    match (branch.kind.as_str(), branch.children.as_slice()) {
        ("expression_statement", [expression, _]) => Some(core(expression)),
        ("block", [_, list, _]) => sole_expression(list),
        ("embedded_statement" | "statement" | "statement_list", [only]) => sole_expression(only),
        _ => None,
    }
}
