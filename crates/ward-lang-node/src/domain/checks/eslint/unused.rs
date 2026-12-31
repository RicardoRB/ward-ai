//! The eslint check of an expression statement that has no effect.

use crate::domain::flags::Flags;
use super::tree::{
    EXPRESSION_STATEMENT, SINGLE, STATEMENT, child_of, is_directive, is_parenthesized, is_string_element, is_string_statement,
    leaf_text, prefixed, singles,
};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const ARGUMENTS: &str = "arguments";
const TEMPLATE: &str = "templateStringLiteral";
const THIS: &str = "this";
const CALL_SIZE: usize = 2;
const CONDITIONAL_SIZE: usize = 5;
const MEMBERS: [&str; 3] = [".", "?.", "["];
const CASTS: [&str; 2] = ["as", "satisfies"];
const LOGICAL: [&str; 3] = ["&&", "||", "??"];
const ASSIGNMENTS: [&str; 16] = [
    "=", "+=", "-=", "*=", "/=", "%=", "**=", "<<=", ">>=", ">>>=", "&=", "|=", "^=", "&&=", "||=",
    "??=",
];
const ALWAYS_DISALLOWED: [&str; 8] = [
    "identifier",
    "identifierName",
    "literal",
    "arrayLiteral",
    "objectLiteral",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "classExpression",
];

/// The options of [`UnusedExpressionsCheck`], as ESLint names them.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnusedExpressionsOptions(Flags);

impl UnusedExpressionsOptions {
    /// A short-circuit whose right side is used is used.
    pub const ALLOW_SHORT_CIRCUIT: u16 = 1;
    /// A ternary whose branches are used is used.
    pub const ALLOW_TERNARY: u16 = 2;
    /// A tagged template is used.
    pub const ALLOW_TAGGED_TEMPLATES: u16 = 4;
    /// JSX counts as an expression with no effect.
    pub const ENFORCE_FOR_JSX: u16 = 8;
    /// A parenthesized string in a prologue is a directive.
    pub const IGNORE_DIRECTIVES: u16 = 16;

    /// The options that are on.
    #[must_use]
    pub const fn new(flags: Flags) -> Self {
        Self(flags)
    }

    const fn has(self, flag: u16) -> bool {
        self.0.has(flag)
    }
}

/// Reports an expression statement that has no effect and calls nothing, like ESLint
/// `no-unused-expressions`. Assignments, calls, `new`, updates, `await`, `yield`, `delete` and
/// `void` are used. The options allow a short-circuit, a ternary or a tagged template to be used,
/// count JSX as an expression when asked, and skip directives that are wrapped in parentheses.
#[derive(Debug, Clone)]
pub struct UnusedExpressionsCheck {
    options: UnusedExpressionsOptions,
    message: String,
}

/// The operand of an unparenthesized cast that a member chain follows: `value satisfies A.B.C` reads
/// as the cast to `A.B` and a member `.C` when the type has three names, and a member can never
/// follow a cast in TypeScript, so the chain belongs to the type.
fn cast_operand(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let parts = &node.children;
    let cast = parts
        .last()
        .is_some_and(|last| last.kind == "satisfiesClause" || last.kind == "asExpression");
    if cast && !parts.is_empty() && !is_parenthesized(node) {
        return parts.first();
    }
    match parts.as_slice() {
        [chain, dot, _] if MEMBERS.contains(&leaf_text(dot).as_str()) => cast_operand(chain),
        _ => None,
    }
}

/// Whether the expression starts with `await`: the tree reads `await tag`x`` as a template after
/// the awaited tag, and the awaited call is the effect.
fn awaits(expression: &SyntaxNode) -> bool {
    expression
        .children
        .first()
        .is_some_and(|first| first.children.is_empty() && leaf_text(first) == "await")
}

impl UnusedExpressionsCheck {
    /// The check.
    #[must_use]
    pub const fn new(options: UnusedExpressionsOptions, message: String) -> Self {
        Self { options, message }
    }

    /// Walks the tree; the leading string statements of a source element list are a prologue.
    fn collect(&self, node: &SyntaxNode, prologue: bool, matches: &mut Vec<RuleMatch>) {
        if node.kind == "sourceElements" {
            let mut elements_prologue = true;
            for element in &node.children {
                elements_prologue = elements_prologue && is_string_element(element);
                self.collect(element, elements_prologue, matches);
            }
            return;
        }
        // the body of a namespace has a directive prologue as a file and a function have
        if node.kind == "namespaceDeclaration"
            && let Some(body) = child_of(node, "statementList")
        {
            self.body(body, matches);
            return;
        }
        if node.kind == EXPRESSION_STATEMENT {
            self.check_statement(node, prologue, matches);
        }
        let carried = prologue && (node.kind == "sourceElement" || node.kind == STATEMENT);
        for child in &node.children {
            self.collect(child, carried, matches);
        }
    }

    fn body(&self, statements: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        let mut prologue = true;
        for statement in &statements.children {
            prologue = prologue && is_string_statement(statement);
            self.collect(statement, prologue, matches);
        }
    }

    fn check_statement(
        &self,
        statement: &SyntaxNode,
        prologue: bool,
        matches: &mut Vec<RuleMatch>,
    ) {
        let expressions = singles(statement);
        if prologue && is_directive(&expressions, self.options.has(UnusedExpressionsOptions::IGNORE_DIRECTIVES)) {
            return;
        }
        let reported = match expressions.as_slice() {
            [] => false,
            [expression] => self.disallowed(expression),
            _ => true,
        };
        if reported {
            matches.push(RuleMatch::at(statement.span, self.message.clone()));
        }
    }

    /// Whether ESLint reports an expression with no effect.
    fn disallowed(&self, expression: &SyntaxNode) -> bool {
        let children = &expression.children;
        // `call()<T>` is an instantiation of what the call gives: the call still runs
        if let [value, arguments] = children.as_slice()
            && arguments.kind == "typeArguments"
        {
            return self.disallowed(value);
        }
        match children.len() {
            0 => leaf_text(expression) == THIS,
            1 => self.single(&children[0]),
            _ if is_parenthesized(expression) => match singles(&children[1]).as_slice() {
                [] => false,
                [inner] => self.disallowed(inner),
                _ => true,
            },
            CALL_SIZE => prefixed(children).unwrap_or_else(|| self.postfix(children)),
            _ => prefixed(children).unwrap_or_else(|| self.infix(children)),
        }
    }

    fn single(&self, child: &SyntaxNode) -> bool {
        if child.children.is_empty() {
            return leaf_text(child) == THIS;
        }
        if child.kind == "jsxElement" || child.kind == "jsxFragment" {
            return self.options.has(UnusedExpressionsOptions::ENFORCE_FOR_JSX);
        }
        if child.kind == SINGLE {
            return self.disallowed(child);
        }
        ALWAYS_DISALLOWED.contains(&child.kind.as_str()) || child.kind == TEMPLATE
    }

    /// A postfix update, a call or a member, a non-null assertion, or a tagged template.
    fn postfix(&self, children: &[SyntaxNode]) -> bool {
        let operator = &children[1];
        if operator.kind == ARGUMENTS {
            return false;
        }
        if operator.kind == TEMPLATE {
            return !self.options.has(UnusedExpressionsOptions::ALLOW_TAGGED_TEMPLATES) && !awaits(&children[0]);
        }
        if operator.kind == "satisfiesClause" {
            return self.disallowed(&children[0]);
        }
        let text = leaf_text(operator);
        if text == "++" || text == "--" {
            return false;
        }
        text != "!" || self.disallowed(&children[0])
    }

    fn infix(&self, children: &[SyntaxNode]) -> bool {
        self.called_or_tagged(children)
            .unwrap_or_else(|| self.operator_use(&leaf_text(&children[1]), children))
    }

    /// A call and a tagged template are used, or a tagged template is when the option says so.
    /// `f?.(x)` may read as `?.` and a parenthesized operand, which is a call as well.
    fn called_or_tagged(&self, children: &[SyntaxNode]) -> Option<bool> {
        let operator = &children[1];
        if operator.kind == ARGUMENTS {
            return Some(false);
        }
        if operator.kind == TEMPLATE {
            return Some(!self.options.has(UnusedExpressionsOptions::ALLOW_TAGGED_TEMPLATES) && !awaits(&children[0]));
        }
        let optional_call = leaf_text(operator) == "?."
            && children.len() > CALL_SIZE
            && (children[2].kind == ARGUMENTS || is_parenthesized(&children[2]));
        optional_call.then_some(false)
    }

    /// A member, an assignment, a logical or cast or conditional operator, or a binary operator.
    fn operator_use(&self, text: &str, children: &[SyntaxNode]) -> bool {
        if MEMBERS.contains(&text) {
            return cast_operand(&children[0]).is_none_or(|operand| self.disallowed(operand));
        }
        if ASSIGNMENTS.contains(&text) {
            return false;
        }
        if LOGICAL.contains(&text) {
            return !self.options.has(UnusedExpressionsOptions::ALLOW_SHORT_CIRCUIT)
                || children.last().is_some_and(|last| self.disallowed(last));
        }
        if CASTS.contains(&text) {
            return self.disallowed(&children[0]);
        }
        if text == "?" && children.len() == CONDITIONAL_SIZE {
            return !self.options.has(UnusedExpressionsOptions::ALLOW_TERNARY)
                || self.disallowed(&children[2])
                || self.disallowed(&children[4]);
        }
        true
    }
}

impl RuleCheck for UnusedExpressionsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, false, &mut matches);
        matches
    }
}
