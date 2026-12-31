//! The eslint check of an optional chain whose short-circuit to `undefined` would throw.

use super::tree::{SINGLE, inner_of, is_parenthesized, leaf_text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const PREFIX_SIZE: usize = 2;
const BINARY_SIZE: usize = 3;
const CONDITIONAL_SIZE: usize = 5;
const OPTIONAL: &str = "?.";
const RELATIONAL: [&str; 2] = ["in", "instanceof"];
const ARITHMETIC: [&str; 6] = ["+", "-", "/", "*", "%", "**"];
const ASSIGNMENT_ARITHMETIC: [&str; 6] = ["+=", "-=", "/=", "*=", "%=", "**="];

/// Reports an optional chain whose short-circuit to `undefined` would throw, or give `NaN` in
/// arithmetic, like ESLint `no-unsafe-optional-chaining`. A chain is unsafe in an operand
/// position, and a parenthesized chain is unsafe where a member, call, tag or `new` takes it.
#[derive(Debug, Clone)]
pub struct UnsafeOptionalChainingCheck {
    disallow_arithmetic: bool,
    message: String,
    arithmetic_message: String,
}

impl UnsafeOptionalChainingCheck {
    /// The check, with whether an arithmetic operation on a chain is reported, the message of an
    /// unsafe chain and the message of an arithmetic operation on a chain.
    #[must_use]
    pub const fn new(
        disallow_arithmetic: bool,
        message: String,
        arithmetic_message: String,
    ) -> Self {
        Self {
            disallow_arithmetic,
            message,
            arithmetic_message,
        }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        match node.kind.as_str() {
            SINGLE => self.expression(node, matches),
            "iterationStatement" => self.for_of(node, matches),
            "classTail" | "classExtendsClause" => self.extends_clause(node, matches),
            "variableDeclaration" => self.destructuring_init(node, matches),
            "argument" | "arrayElement" => self.spread(node, matches),
            _ => {}
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }

    /// The expression forms: calls, members, tags, `new`, operations and assignments.
    fn expression(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let children = &node.children;
        if is_operation(children) {
            let (operands, text) = self.checked(children);
            for operand in operands {
                check_operand(operand, text, matches);
            }
        }
        if children.len() > 1 && leaf_text(&children[0]) == "new" {
            check_operand(&children[1], &self.message, matches);
        }
        self.access_or_call(children, matches);
    }

    /// A member, call or tag whose object is parenthesized: the parentheses end the chain.
    fn access_or_call(&self, children: &[SyntaxNode], matches: &mut Vec<RuleMatch>) {
        if children.len() < PREFIX_SIZE || children[0].kind != SINGLE {
            return;
        }
        if is_access(&children[1]) && !is_optional_call(&children[1]) && is_parenthesized(&children[0]) {
            check_operand(&children[0], &self.message, matches);
        }
    }

    /// Which operands of an operation are checked: its sides, under the message of its kind.
    fn checked<'t>(&self, children: &'t [SyntaxNode]) -> (Vec<&'t SyntaxNode>, &str) {
        if children.len() == PREFIX_SIZE {
            self.unary(children)
        } else {
            self.binary(children)
        }
    }
}

/// The contexts that use the result of an optional chain.
impl UnsafeOptionalChainingCheck {
    fn unary<'t>(&self, children: &'t [SyntaxNode]) -> (Vec<&'t SyntaxNode>, &str) {
        let op = leaf_text(&children[0]);
        if self.disallow_arithmetic && (op == "-" || op == "+") {
            (vec![&children[1]], &self.arithmetic_message)
        } else {
            (Vec::new(), &self.message)
        }
    }

    fn binary<'t>(&self, children: &'t [SyntaxNode]) -> (Vec<&'t SyntaxNode>, &str) {
        let op = leaf_text(&children[1]);
        let (left, right) = (&children[0], &children[2]);
        if RELATIONAL.contains(&op.as_str()) {
            return (vec![right], &self.message);
        }
        if self.disallow_arithmetic && ARITHMETIC.contains(&op.as_str()) {
            return (vec![left, right], &self.arithmetic_message);
        }
        if self.disallow_arithmetic && ASSIGNMENT_ARITHMETIC.contains(&op.as_str()) {
            return (vec![right], &self.arithmetic_message);
        }
        if op == "=" && is_pattern(left) {
            return (vec![right], &self.message);
        }
        (Vec::new(), &self.message)
    }

    fn for_of(&self, statement: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        for pair in statement.children.windows(2) {
            if leaf_text(&pair[0]) == "of" && pair[1].kind == "expressionSequence" {
                for child in &pair[1].children {
                    check_operand(child, &self.message, matches);
                }
            }
        }
    }

    /// The superclass of a class; a TypeScript heritage holds a type reference instead.
    fn extends_clause(&self, clause: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        for pair in clause.children.windows(2) {
            if leaf_text(&pair[0]) != "extends" {
                continue;
            }
            let superclass = &pair[1];
            if superclass.kind == "typeReference" {
                if leaf_text(superclass).contains(OPTIONAL) {
                    matches.push(RuleMatch::at(superclass.span, self.message.clone()));
                }
            } else {
                check_operand(superclass, &self.message, matches);
            }
        }
    }

    fn destructuring_init(&self, declaration: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if is_pattern(declaration) && declaration.children.len() == BINARY_SIZE {
            check_operand(&declaration.children[2], &self.message, matches);
        }
    }

    fn spread(&self, element: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let children = &element.children;
        if children.len() == PREFIX_SIZE && leaf_text(&children[0]) == "..." {
            check_operand(&children[1], &self.message, matches);
        }
    }
}

impl RuleCheck for UnsafeOptionalChainingCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}

/// `value?.()`: the call itself takes the `undefined`.
fn is_optional_call(access: &SyntaxNode) -> bool {
    access.kind == "arguments" && access.children.iter().any(|child| leaf_text(child) == OPTIONAL)
}

/// A call's arguments, a tag's template, or a `.` or `[` member access.
fn is_access(second: &SyntaxNode) -> bool {
    if second.kind == "arguments" || second.kind == "templateStringLiteral" {
        return true;
    }
    let text = leaf_text(second);
    text == "." || text == "["
}

/// The operand of a position: its logical, conditional or await parts are operands in turn, and
/// a chain with an optional access is reported where it starts. Anything else is not checked.
fn check_operand(operand: &SyntaxNode, text: &str, matches: &mut Vec<RuleMatch>) {
    if operand.kind != SINGLE {
        return;
    }
    let inner = inner_of(operand);
    let parts = sub_operands(inner);
    if parts.is_empty() {
        if chain_has_optional(inner) {
            matches.push(RuleMatch::at(inner.span, text.to_owned()));
        }
        return;
    }
    for part in parts {
        check_operand(part, text, matches);
    }
}

/// An operation is a unary operator with its operand, or a binary one with its two sides.
fn is_operation(children: &[SyntaxNode]) -> bool {
    (children.len() == PREFIX_SIZE && is_operator(&children[0]))
        || (children.len() == BINARY_SIZE && is_operator(&children[1]))
}

/// An operator is a token, or the assignment operator node that holds one.
fn is_operator(node: &SyntaxNode) -> bool {
    node.children.is_empty() || node.kind == "assignmentOperator"
}

/// A destructuring target: an array or object literal, held directly or in an assignable.
fn is_pattern(target: &SyntaxNode) -> bool {
    target.children.iter().any(|child| {
        is_pattern_kind(child)
            || (child.kind == "assignable" && child.children.iter().any(is_pattern_kind))
    })
}

fn is_pattern_kind(node: &SyntaxNode) -> bool {
    node.kind == "arrayLiteral" || node.kind == "objectLiteral"
}

/// The operands a logical, conditional or await expression passes its value through.
fn sub_operands(inner: &SyntaxNode) -> Vec<&SyntaxNode> {
    let children = &inner.children;
    match children.len() {
        BINARY_SIZE => match leaf_text(&children[1]).as_str() {
            "||" | "??" => vec![&children[2]],
            "&&" => vec![&children[0], &children[2]],
            _ => Vec::new(),
        },
        CONDITIONAL_SIZE if leaf_text(&children[1]) == "?" => vec![&children[2], &children[4]],
        PREFIX_SIZE if leaf_text(&children[0]) == "await" => vec![&children[1]],
        _ => Vec::new(),
    }
}

/// Whether a chain has an optional access at its own level or below it, without parentheses.
fn chain_has_optional(expression: &SyntaxNode) -> bool {
    let children = &expression.children;
    if children.len() < PREFIX_SIZE || is_parenthesized(expression) {
        return false;
    }
    let second = &children[1];
    if leaf_text(second) == OPTIONAL {
        return true;
    }
    is_access(second) && children[0].kind == SINGLE && chain_has_optional(&children[0])
}
