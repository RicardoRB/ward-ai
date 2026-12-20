//! The check of operations whose outcome does not depend on their operands.

use super::{leaf_text, nodes_of};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const SINGLE: &str = "singleExpression";
const SEQUENCE: &str = "expressionSequence";
const LITERAL: &str = "literal";
const NULL: &str = "null";
const UNDEFINED: &str = "undefined";
const VOID: &str = "void";
const NEW: &str = "new";
const TEMPLATE: &str = "templateStringLiteral";
const ATOM: &str = "templateStringAtom";
const IDENTIFIER: &str = "identifier";
const IDENTIFIER_NAME: &str = "identifierName";
const ASSIGN: &str = "=";
const NULLISH: &str = "??";
const LOGICAL: [&str; 2] = ["&&", "||"];
const EQUALITY: [&str; 4] = ["==", "!=", "===", "!=="];
const NON_NULLISH_CALLS: [&str; 3] = ["Boolean", "String", "Number"];
const CONTAINERS: [&str; 5] = [
    "objectLiteral",
    "arrayLiteral",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "classExpression",
];
const BINARY_VALUES: [&str; 18] = [
    "+",
    "-",
    "*",
    "/",
    "%",
    "|",
    "^",
    "&",
    "**",
    "<<",
    ">>",
    ">>>",
    "<",
    ">",
    "<=",
    ">=",
    "in",
    "instanceof",
];
const BINARY_SIZE: usize = 3;
const PREFIX_SIZE: usize = 2;

/// Reports an operation whose outcome does not depend on its operands, like ESLint
/// `no-constant-binary-expression`: a nullish coalescing on a left side that is never nullish, a
/// logical operator on a left side that is always truthy, and an equality against `null` or
/// `undefined` with a value that is never nullish. Variables and calls other than `Boolean`,
/// `String` and `Number` are not judged.
#[derive(Debug, Clone)]
pub struct ConstantBinaryExpressionCheck {
    operand_message: String,
    short_circuit_message: String,
}

impl ConstantBinaryExpressionCheck {
    /// The check: `operand_message` for an equality with a constant side, and
    /// `short_circuit_message` for a constant left side of a short-circuit operator.
    #[must_use]
    pub const fn new(operand_message: String, short_circuit_message: String) -> Self {
        Self {
            operand_message,
            short_circuit_message,
        }
    }

    fn operation(&self, node: &SyntaxNode) -> Option<RuleMatch> {
        let [left, operator, right] = node.children.as_slice() else {
            return None;
        };
        let op = leaf_text(operator);
        if LOGICAL.contains(&op.as_str()) && truthiness_constant(left)
            || op == NULLISH && nullish_constant(left, false)
        {
            return Some(RuleMatch::at(left.span, self.short_circuit_message.clone()));
        }
        (EQUALITY.contains(&op.as_str()) && equality_constant(left, right))
            .then(|| RuleMatch::at(node.span, self.operand_message.clone()))
    }
}

impl RuleCheck for ConstantBinaryExpressionCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        nodes_of(root, &[SINGLE])
            .into_iter()
            .filter(|node| node.children.len() == BINARY_SIZE)
            .filter_map(|node| self.operation(node))
            .collect()
    }
}

/// An equality is constant when one side is `null` or `undefined` and the other is never nullish.
fn equality_constant(left: &SyntaxNode, right: &SyntaxNode) -> bool {
    nullish(left) && nullish_constant(right, false)
        || nullish(right) && nullish_constant(left, false)
}

/// Whether a value is `null`, `undefined` or a `void` expression.
fn nullish(expression: &SyntaxNode) -> bool {
    let inner = inner_of(expression);
    let voided = inner.children.len() == PREFIX_SIZE && leaf_text(&inner.children[0]) == VOID;
    let text = leaf_text(inner);
    text == NULL || text == UNDEFINED || voided
}

/// Whether the value is never null or undefined.
fn nullish_constant(expression: &SyntaxNode, non_nullish: bool) -> bool {
    let inner = inner_of(expression);
    if non_nullish && nullish(inner) {
        return false;
    }
    if let [child] = inner.children.as_slice() {
        return never_nullish(child);
    }
    never_nullish_operation(inner)
}

fn never_nullish(child: &SyntaxNode) -> bool {
    if child.kind == LITERAL {
        return leaf_text(child) != NULL;
    }
    CONTAINERS.contains(&child.kind.as_str()) || child.kind == TEMPLATE
}

fn never_nullish_operation(node: &SyntaxNode) -> bool {
    let children = &node.children;
    if children.len() == PREFIX_SIZE {
        return nullish(node);
    }
    if children.len() == BINARY_SIZE
        && let Some(verdict) = binary_operation(children)
    {
        return verdict;
    }
    children
        .first()
        .is_some_and(|first| leaf_text(first) == NEW)
        || constructor_call(children)
}

/// The verdict of a binary operation that decides it, or `None` when the operator does not.
fn binary_operation(children: &[SyntaxNode]) -> Option<bool> {
    let operator = leaf_text(&children[1]);
    if operator == NULLISH {
        return Some(nullish_constant(&children[2], true));
    }
    if operator == ASSIGN {
        return Some(nullish_constant(&children[2], false));
    }
    BINARY_VALUES.contains(&operator.as_str()).then_some(true)
}

fn constructor_call(children: &[SyntaxNode]) -> bool {
    let [callee, _] = children else {
        return false;
    };
    NON_NULLISH_CALLS.contains(&leaf_text(callee).as_str())
        && matches!(callee.children.as_slice(), [name] if name.kind == IDENTIFIER || name.kind == IDENTIFIER_NAME)
}

/// Whether a logical operator's left side is always truthy: a literal, a container or a function.
fn truthiness_constant(expression: &SyntaxNode) -> bool {
    let inner = inner_of(expression);
    let [child] = inner.children.as_slice() else {
        return false;
    };
    if child.kind == LITERAL {
        return !is_substituted_blank(child);
    }
    CONTAINERS.contains(&child.kind.as_str())
}

/// Whether a literal is a template whose truthiness depends on its substitutions: it has at
/// least one and no text of its own outside them (`` `${a}${b}` `` can be empty).
fn is_substituted_blank(literal: &SyntaxNode) -> bool {
    let [template] = literal.children.as_slice() else {
        return false;
    };
    if template.kind != TEMPLATE {
        return false;
    }
    let atoms = || template.children.iter().filter(|atom| atom.kind == ATOM);
    let substituted = atoms().any(|atom| atom.children.iter().any(|c| c.kind == SINGLE));
    substituted && atoms().all(|atom| atom.children.iter().any(|c| c.kind == SINGLE))
}

fn is_parenthesized(expression: &SyntaxNode) -> bool {
    matches!(expression.children.as_slice(), [open, _, close] if leaf_text(open) == "(" && leaf_text(close) == ")")
}

/// The expression wrapped by parentheses, or the expression itself when it is not wrapped.
fn inner_of(expression: &SyntaxNode) -> &SyntaxNode {
    if !is_parenthesized(expression) {
        return expression;
    }
    match singles(&expression.children[1]).as_slice() {
        [inner] => inner_of(inner),
        _ => expression,
    }
}

/// The single expressions of an expression sequence, or of the sequence a node holds.
fn singles(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let items: &[SyntaxNode] = if node.kind == SEQUENCE {
        &node.children
    } else {
        node.children
            .iter()
            .find(|child| child.kind == SEQUENCE)
            .map_or(&[], |sequence| sequence.children.as_slice())
    };
    items.iter().filter(|item| item.kind == SINGLE).collect()
}
