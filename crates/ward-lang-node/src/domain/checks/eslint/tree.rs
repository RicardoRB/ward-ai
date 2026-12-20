//! The tree queries the eslint checks share: the text of a node's leaves and the shapes of
//! expression statements, directives and parenthesized expressions.

use ward_analysis_api::domain::ir::SyntaxNode;

/// The tokens of the shortest commonjs patterns: `require (`, `module . exports` and `exports . name`.
const COMMONJS_PATTERN_LENGTH: usize = 3;

pub(super) const SINGLE: &str = "singleExpression";
pub(super) const SEQUENCE: &str = "expressionSequence";
pub(super) const EXPRESSION_STATEMENT: &str = "expressionStatement";
pub(super) const STATEMENT: &str = "statement";
const LITERAL: &str = "literal";
const STRING: &str = "StringLiteral";
const PARENTHESIZED_SIZE: usize = 3;
const USED_PREFIXES: [&str; 7] = ["void", "delete", "await", "yield", "new", "++", "--"];
const UNARY: [&str; 5] = ["!", "-", "+", "~", "typeof"];
const MODULE_STATEMENTS: [&str; 2] = ["importStatement", "exportStatement"];

/// Nested functions, accessors, methods and classes: their returns belong to them.
pub(super) const NESTED_BODIES: [&str; 10] = [
    "functionDeclaration",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "methodDefinition",
    "propertyAssignment",
    "propertyMemberDeclaration",
    "constructorDeclaration",
    "getAccessor",
    "setAccessor",
    "classDeclaration",
];

/// The text of the leaves below `node`, in order, comments included; a leaf's text is its own.
pub(super) fn leaf_text(node: &SyntaxNode) -> String {
    let mut out = String::new();
    append(node, &mut out);
    out
}

fn append(node: &SyntaxNode, out: &mut String) {
    if node.children.is_empty() {
        out.push_str(node.fields.get("text").map_or("", String::as_str));
        return;
    }
    for child in &node.children {
        append(child, out);
    }
}

/// Whether `node` has a direct child of `kind`.
pub(super) fn has_child(node: &SyntaxNode, kind: &str) -> bool {
    node.children.iter().any(|child| child.kind == kind)
}

/// The first direct child of `node` of `kind`.
pub(super) fn child_of<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

/// Whether the tree holds an import or export declaration.
pub(super) fn is_module(node: &SyntaxNode) -> bool {
    MODULE_STATEMENTS.contains(&node.kind.as_str()) || exported_element(node) || node.children.iter().any(is_module)
}

/// Whether the tree calls `require(`, or reads `module.exports` or `exports.`: such a file is no ES module, so it
/// is a commonjs script whatever its extension.
pub(super) fn uses_commonjs(node: &SyntaxNode) -> bool {
    let mut tokens = Vec::new();
    collect_leaves(node, &mut tokens);
    tokens.windows(COMMONJS_PATTERN_LENGTH).any(|window| {
        matches!(window, ["require", "(", _] | ["module", ".", "exports"] | ["exports", ".", _])
    })
}

fn collect_leaves<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t str>) {
    if node.children.is_empty() {
        out.push(node.fields.get("text").map_or("", String::as_str));
        return;
    }
    for child in &node.children {
        collect_leaves(child, out);
    }
}

/// A TypeScript `export` declaration: the grammar puts `'export'` before the statement of its
/// source element, with no `exportStatement` around them.
fn exported_element(node: &SyntaxNode) -> bool {
    node.kind == "sourceElement" && node.children.first().is_some_and(|first| first.kind == "'export'")
}

/// Whether a source element is a directive: one string expression at the start of a body.
pub(super) fn is_string_element(element: &SyntaxNode) -> bool {
    expression_statement_of(element).is_some_and(|statement| {
        let expressions = singles(statement);
        expressions.len() == 1 && is_string_literal(inner_of(expressions[0]))
    })
}

/// The directive test: a string expression, parenthesized only when the option allows it.
pub(super) fn is_directive(expressions: &[&SyntaxNode], ignore_directives: bool) -> bool {
    let [expression] = expressions else {
        return false;
    };
    let parenthesized = is_parenthesized(expression);
    let inner = if parenthesized {
        inner_of(expression)
    } else {
        expression
    };
    is_string_literal(inner) && (!parenthesized || ignore_directives)
}

/// The statement of a source element, when the element is one expression statement.
fn expression_statement_of(element: &SyntaxNode) -> Option<&SyntaxNode> {
    child_of(element, STATEMENT).and_then(|statement| child_of(statement, EXPRESSION_STATEMENT))
}

fn is_string_literal(expression: &SyntaxNode) -> bool {
    let [literal] = expression.children.as_slice() else {
        return false;
    };
    literal.kind == LITERAL && has_child(literal, STRING)
}

/// Whether `expression` is `( ... )`.
pub(super) fn is_parenthesized(expression: &SyntaxNode) -> bool {
    let children = &expression.children;
    children.len() == PARENTHESIZED_SIZE
        && leaf_text(&children[0]) == "("
        && leaf_text(&children[2]) == ")"
}

/// The expression wrapped by parentheses, or the expression itself when it is not wrapped.
pub(super) fn inner_of(expression: &SyntaxNode) -> &SyntaxNode {
    if !is_parenthesized(expression) {
        return expression;
    }
    match singles(&expression.children[1]).as_slice() {
        [inner] => inner_of(inner),
        _ => expression,
    }
}

/// The single expressions of an expression sequence, or of the sequence a node holds.
pub(super) fn singles(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let items: &[SyntaxNode] = if node.kind == SEQUENCE {
        &node.children
    } else {
        child_of(node, SEQUENCE).map_or(&[], |sequence| sequence.children.as_slice())
    };
    items.iter().filter(|item| item.kind == SINGLE).collect()
}

/// A prefix operator with a leading token: a used one is false, a unary one is true.
pub(super) fn prefixed(children: &[SyntaxNode]) -> Option<bool> {
    if !children[0].children.is_empty() {
        return None;
    }
    let first = leaf_text(&children[0]);
    if USED_PREFIXES.contains(&first.as_str()) {
        return Some(false);
    }
    UNARY.contains(&first.as_str()).then_some(true)
}

/// Whether an anonymous function is an arrow function: the TypeScript tree wraps the arrow in an
/// `arrowFunctionDeclaration`, the JavaScript tree has its `=>` directly.
pub(super) fn is_arrow(function: &SyntaxNode) -> bool {
    has_child(function, "arrowFunctionDeclaration") || has_child(function, "'=>'")
}

/// The arguments of a call: they stand in an `argumentList` in TypeScript trees, and directly in
/// the `arguments` node in JavaScript trees.
pub(super) fn arguments_of(arguments: &SyntaxNode) -> Vec<&SyntaxNode> {
    let holder = child_of(arguments, "argumentList").unwrap_or(arguments);
    holder.children.iter().filter(|child| child.kind == "argument").collect()
}
