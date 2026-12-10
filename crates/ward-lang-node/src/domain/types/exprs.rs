//! Reading expression nodes, as 0.12.x `Exprs` does.

use super::read::sigs::is_identifier;
use super::tree::{child, children, has_token, leaves, parts, text};
use ward_analysis_api::domain::ir::SyntaxNode;

pub const SINGLE: &str = "singleExpression";
pub const IDENTIFIER_NAME: &str = "identifierName";
const SEQUENCE: &str = "expressionSequence";
const EXPRESSION_KINDS: [&str; 8] = [SINGLE, SEQUENCE, "literal", IDENTIFIER_NAME, "arrayLiteral", "objectLiteral", "anonymousFunction", "arrowFunctionDeclaration"];

pub fn is_expression(kind: &str) -> bool {
    EXPRESSION_KINDS.contains(&kind)
}

pub fn is_name_kind(kind: &str) -> bool {
    kind == IDENTIFIER_NAME || kind == "identifier"
}

/// The name node that `node` is or wraps alone.
pub fn name_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if is_name_kind(&node.kind) {
        return Some(node);
    }
    let found = parts(node);
    if found.len() == 1 { name_of(found[0]) } else { None }
}

/// The one token of `node`, empty when it has more.
pub fn token(node: &SyntaxNode) -> String {
    let tokens = leaves(node);
    if node.children.len() <= 1 && tokens.len() == 1 { tokens.into_iter().next().unwrap_or_default() } else { String::new() }
}

/// The argument nodes of an `arguments` node.
pub fn arguments(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for part in parts(node) {
        match part.kind.as_str() {
            "argumentList" => found.extend(children(part, "argument")),
            SEQUENCE => found.extend(children(part, SINGLE)),
            SINGLE => found.push(part),
            _ => {}
        }
    }
    found
}

/// The expression an `argument` holds, or the node itself.
pub fn argument_value(argument: &SyntaxNode) -> &SyntaxNode {
    if argument.kind != "argument" {
        return argument;
    }
    child(argument, SINGLE).unwrap_or(argument)
}

pub fn is_spread(argument: &SyntaxNode) -> bool {
    argument.kind == "argument" && has_token(argument, "...")
}
/// The name after a `.` or `?.` in the parts of a member access.
pub fn member_name(found: &[&SyntaxNode]) -> Option<String> {
    for index in 1..found.len().saturating_sub(1) {
        let written = token(found[index]);
        if written == "." || written == "?." {
            let name = found[index + 1];
            return is_name(name).then(|| text(name));
        }
    }
    None
}

fn is_name(node: &SyntaxNode) -> bool {
    is_identifier(&text(node)) && (node.kind == IDENTIFIER_NAME || node.children.len() == 1 || parts(node).len() == 1)
}
/// Whether the member access in `found` is optional.
pub fn is_optional(found: &[&SyntaxNode]) -> bool {
    let tokens: Vec<String> = found.iter().map(|part| token(part)).collect();
    tokens.iter().any(|written| written == "?.") || (tokens.iter().any(|written| written == "?") && tokens.iter().any(|written| written == "."))
}
