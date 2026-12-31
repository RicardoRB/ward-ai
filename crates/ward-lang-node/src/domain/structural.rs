//! The structural rules of TypeScript and JavaScript: the metric is named by the rule id, and the
//! body holds only its limit. They count functions, decisions, lines and nesting as ESLint's
//! `complexity`, `max-lines-per-function`, `max-params`, `max-lines`, `max-depth` and
//! `camelcase` do, over the error-free tree.

use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The default limits of the metrics.
const DEFAULT_FUNCTION_LENGTH: usize = 50;
const DEFAULT_PARAMETER_COUNT: usize = 3;
const DEFAULT_COMPLEXITY: usize = 20;
const DEFAULT_FILE_LENGTH: usize = 300;
const DEFAULT_NESTING_DEPTH: usize = 4;
const DEFAULT_STATEMENT_COUNT: usize = 30;

const TEXT: &str = "text";
const END_OF_FILE: &str = "<EOF>";
const IDENTIFIER: &str = "Identifier";
const ERROR: &str = "error";

/// Nodes that start a function; a function also needs a parameter list or a body.
const FUNCTION: [&str; 5] = [
    "functionDeclaration",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "methodDefinition",
    "propertyMemberDeclaration",
];
const HEADER: [&str; 3] = ["callSignature", "formalParameterList", "arrowFunctionParameters"];
const BODY: [&str; 2] = ["functionBody", "arrowFunctionBody"];
const PARAMETER: [&str; 2] = ["parameter", "formalParameterArg"];
/// Types, whose function types hold parameters that belong to no counted function.
const TYPE: [&str; 2] = ["typeAnnotation", "typeParameters"];

/// Statements and clauses that each add one decision point.
const BRANCH: [&str; 4] = ["ifStatement", "iterationStatement", "caseClause", "catchProduction"];
/// The expression kind whose operator tokens are direct children.
const EXPRESSION: &str = "singleExpression";
const DECISION_TOKEN: [&str; 4] = ["'&&'", "'||'", "'??'", "'?'"];

/// Statements that nest their body one level deeper.
const NESTING: [&str; 5] = ["ifStatement", "iterationStatement", "switchStatement", "tryStatement", "withStatement"];

/// Statements that the statement count adds up, nested ones included.
const STATEMENT: [&str; 11] = [
    "expressionStatement",
    "variableStatement",
    "ifStatement",
    "iterationStatement",
    "returnStatement",
    "throwStatement",
    "breakStatement",
    "continueStatement",
    "tryStatement",
    "switchStatement",
    "debuggerStatement",
];

/// Declarations whose first identifier is a name the naming rule checks.
const DECLARATION: [&str; 4] = ["functionDeclaration", "variableDeclaration", "parameter", "formalParameterArg"];

/// One finding of a structural rule: where, and the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Structural {
    /// The place of the finding.
    pub span: Span,
    /// The message.
    pub message: String,
}

/// The metrics a structural rule may name after the slash of its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    /// Lines of a function.
    FunctionLength,
    /// Formal parameters of a function.
    ParameterCount,
    /// Cyclomatic complexity of a function.
    Complexity,
    /// Lines of a file, to its last token.
    FileLength,
    /// Nesting of blocks in a function.
    NestingDepth,
    /// Statements of a function, the ones of nested functions left out.
    StatementCount,
    /// `if` statements inside `if` statements.
    NestedIf,
    /// Loops inside loops.
    NestedFor,
    /// `try` statements inside `try` statements.
    NestedTry,
}

impl Metric {
    /// The metric a rule names, with its default limit.
    #[must_use]
    pub fn named(name: &str) -> Option<(Self, usize)> {
        match name {
            "function-length" => Some((Self::FunctionLength, DEFAULT_FUNCTION_LENGTH)),
            "parameter-count" => Some((Self::ParameterCount, DEFAULT_PARAMETER_COUNT)),
            "complexity" => Some((Self::Complexity, DEFAULT_COMPLEXITY)),
            "file-length" => Some((Self::FileLength, DEFAULT_FILE_LENGTH)),
            "nesting-depth" => Some((Self::NestingDepth, DEFAULT_NESTING_DEPTH)),
            "executable-statement-count" => Some((Self::StatementCount, DEFAULT_STATEMENT_COUNT)),
            "nested-if-depth" => Some((Self::NestedIf, 1)),
            "nested-for-depth" => Some((Self::NestedFor, 1)),
            "nested-try-depth" => Some((Self::NestedTry, 1)),
            _ => None,
        }
    }

    /// The findings of the metric over `root` past `limit`.
    #[must_use]
    pub fn findings(self, root: &SyntaxNode, limit: usize) -> Vec<Structural> {
        let tree = without_errors(root);
        match self {
            Self::FunctionLength => per_function(&tree, limit, |f| lines(&f.span), "lines"),
            Self::ParameterCount => per_function(&tree, limit, parameter_count, "parameters"),
            Self::Complexity => complexities(&tree)
                .into_iter()
                .filter(|(_, value)| *value > limit)
                .map(|(span, value)| Structural { span, message: format!("Function has complexity {value} (limit {limit})") })
                .collect(),
            Self::FileLength => file_length(&tree, limit),
            Self::NestingDepth => nesting(&tree, limit),
            Self::StatementCount => per_function(&tree, limit, statement_count, "statements"),
            Self::NestedIf => nested(&tree, "ifStatement", limit),
            Self::NestedFor => nested(&tree, "iterationStatement", limit),
            Self::NestedTry => nested(&tree, "tryStatement", limit),
        }
    }
}

/// Every function of `root` with its cyclomatic complexity, outer functions first: one plus each
/// branch, loop, case, catch, logical operator and conditional, nested functions left out.
#[must_use]
pub fn complexities(root: &SyntaxNode) -> Vec<(Span, usize)> {
    functions(&without_errors(root))
        .iter()
        .map(|function| (function.span, 1 + function.children.iter().map(decisions_in).sum::<usize>()))
        .collect()
}

fn per_function(root: &SyntaxNode, limit: usize, measure: impl Fn(&SyntaxNode) -> usize, unit: &str) -> Vec<Structural> {
    functions(root)
        .into_iter()
        .filter_map(|function| {
            let value = measure(function);
            (value > limit).then(|| Structural { span: function.span, message: format!("Function has {value} {unit} (limit {limit})") })
        })
        .collect()
}

/// The lines from the first token to the last: a licence or note above the code is not counted.
fn file_length(root: &SyntaxNode, limit: usize) -> Vec<Structural> {
    let lines = (last_line(root) + 1).saturating_sub(root.span.start_line());
    if lines <= limit {
        return Vec::new();
    }
    vec![Structural { span: root.span, message: format!("File has {lines} lines (limit {limit})") }]
}

fn nesting(root: &SyntaxNode, limit: usize) -> Vec<Structural> {
    let mut found = Vec::new();
    for function in functions(root) {
        for child in &function.children {
            scan(child, 0, false, limit, &mut found);
        }
    }
    found
}

/// The statements of `kind` that sit inside more than `limit` statements of the same kind of their
/// function; an `else if` is not a deeper `if`.
fn nested(root: &SyntaxNode, kind: &str, limit: usize) -> Vec<Structural> {
    let mut found = Vec::new();
    scan_kind(root, 0, false, (kind, limit), &mut found);
    found
}

fn scan_kind(node: &SyntaxNode, depth: usize, else_branch: bool, (kind, limit): (&str, usize), found: &mut Vec<Structural>) {
    let own = node.kind == kind && !(else_branch && node.kind == "ifStatement");
    if own && depth > limit {
        found.push(Structural { span: node.span, message: format!("Statement is nested {depth} deep in statements of its kind (limit {limit})") });
    }
    let inner = if own { depth + 1 } else { depth };
    for (index, child) in node.children.iter().enumerate() {
        let next = if is_function(child) { 0 } else { inner };
        scan_kind(child, next, is_else_child(node, index, else_branch), (kind, limit), found);
    }
}

fn statement_count(function: &SyntaxNode) -> usize {
    function.children.iter().map(statements_in).sum()
}

fn statements_in(node: &SyntaxNode) -> usize {
    if is_function(node) {
        return 0;
    }
    usize::from(STATEMENT.contains(&node.kind.as_str())) + node.children.iter().map(statements_in).sum::<usize>()
}

fn scan(node: &SyntaxNode, depth: usize, else_branch: bool, limit: usize, found: &mut Vec<Structural>) {
    if node.kind == "block" && depth > limit {
        found.push(Structural { span: node.span, message: format!("Block is nested {depth} deep (limit {limit})") });
    }
    let else_if = else_branch && node.kind == "ifStatement";
    let inner = if NESTING.contains(&node.kind.as_str()) && !else_if { depth + 1 } else { depth };
    for (index, child) in node.children.iter().enumerate() {
        if !is_function(child) {
            scan(child, inner, is_else_child(node, index, else_branch), limit, found);
        }
    }
}

fn is_else_child(parent: &SyntaxNode, index: usize, parent_is_else: bool) -> bool {
    let after_else = parent.kind == "ifStatement" && index > 0 && parent.children[index - 1].kind == "'else'";
    after_else || (parent.kind == "statement" && parent_is_else)
}

/// The findings of the naming rule: a declared function, variable or parameter whose name has an
/// underscore between its letters, unless it is all caps.
#[must_use]
pub fn naming(root: &SyntaxNode) -> Vec<Structural> {
    let mut found = Vec::new();
    collect_names(&without_errors(root), &mut found);
    found
}

fn collect_names(node: &SyntaxNode, found: &mut Vec<Structural>) {
    if DECLARATION.contains(&node.kind.as_str()) {
        for name in declared_names(node).into_iter().flatten() {
            let text = name.fields.get(TEXT).map_or("", String::as_str);
            if underscored(text) {
                found.push(Structural { span: name.span, message: format!("Identifier '{text}' is not camelCase") });
            }
        }
    }
    node.children.iter().for_each(|child| collect_names(child, found));
}

/// The names a declaration introduces; in an object pattern, the name after each colon.
fn declared_names(declaration: &SyntaxNode) -> Vec<Option<&SyntaxNode>> {
    let Some(pattern) = object_pattern(declaration) else {
        return vec![renamed_first(declaration).or_else(|| first_identifier(declaration))];
    };
    pattern
        .children
        .iter()
        .filter(|property| property.kind == "propertyAssignment")
        .filter_map(|property| property.children.last())
        .map(first_identifier)
        .collect()
}

fn object_pattern(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    let first = declaration.children.first().filter(|first| first.kind == "assignable")?;
    first.children.first().filter(|literal| literal.kind == "objectLiteral")
}

/// The new name of the first property of a pattern that stands without `assignable`, when that
/// property renames what it reads: `{ source_name: name }` declares `name`.
fn renamed_first(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    let pattern = declaration.children.first().filter(|first| first.kind == "objectLiteral")?;
    let property = pattern.children.iter().find(|child| child.kind == "propertyAssignment")?;
    property.children.iter().any(|child| child.kind == "':'").then(|| property.children.last()).flatten().and_then(first_identifier)
}

fn underscored(name: &str) -> bool {
    let inner = name.trim_matches('_');
    inner.contains('_') && inner != inner.to_uppercase()
}

fn first_identifier(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == IDENTIFIER {
        return Some(node);
    }
    node.children.iter().find_map(first_identifier)
}

/// `root` without the error nodes the parser inserts where the source is broken.
/// Each node is copied once, without its children, so the copy costs the size of the tree.
fn without_errors(node: &SyntaxNode) -> SyntaxNode {
    SyntaxNode {
        kind: node.kind.clone(),
        span: node.span,
        fields: node.fields.clone(),
        children: node.children.iter().filter(|child| child.kind != ERROR).map(without_errors).collect(),
    }
}

fn is_function(node: &SyntaxNode) -> bool {
    let has = |kinds: &[&str]| node.children.iter().any(|child| kinds.contains(&child.kind.as_str()));
    FUNCTION.contains(&node.kind.as_str()) && (has(&HEADER) || has(&BODY))
}

fn functions(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    // Depth-first, children in order, so outer functions come before those they contain.
    while let Some(node) = pending.pop() {
        if is_function(node) {
            found.push(node);
        }
        pending.extend(node.children.iter().rev());
    }
    found
}

fn decisions_in(node: &SyntaxNode) -> usize {
    if is_function(node) {
        return 0;
    }
    let own = if BRANCH.contains(&node.kind.as_str()) {
        1
    } else if node.kind == EXPRESSION {
        node.children.iter().filter(|child| DECISION_TOKEN.contains(&child.kind.as_str())).count()
    } else {
        0
    };
    own + node.children.iter().map(decisions_in).sum::<usize>()
}

fn parameter_count(function: &SyntaxNode) -> usize {
    function.children.iter().map(count_parameters).sum()
}

fn count_parameters(node: &SyntaxNode) -> usize {
    if PARAMETER.contains(&node.kind.as_str()) {
        // `this: T` types the receiver; a caller passes no argument for it.
        return usize::from(first_leaf(node) != Some("this"));
    }
    // A function type in the return type or a constraint has parameters of its own.
    if BODY.contains(&node.kind.as_str()) || TYPE.contains(&node.kind.as_str()) || is_function(node) {
        return 0;
    }
    node.children.iter().map(count_parameters).sum()
}

fn first_leaf(node: &SyntaxNode) -> Option<&str> {
    match node.children.first() {
        Some(child) => first_leaf(child),
        None => node.fields.get(TEXT).map(String::as_str),
    }
}

fn last_line(node: &SyntaxNode) -> usize {
    let own = node.fields.get(TEXT).filter(|text| *text != END_OF_FILE).map_or(0, |_| node.span.end_line());
    node.children.iter().map(last_line).fold(own, usize::max)
}

const fn lines(span: &Span) -> usize {
    span.end_line() - span.start_line() + 1
}
