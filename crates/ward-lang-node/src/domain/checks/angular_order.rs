//! The checks of what Angular code puts first: the injections of a class, the keys of a decorator
//! and the reads of a reactive context.

use super::angular::{
    CLASS, DECORATOR, MEMBER, SINGLE, angular_classes, core_imports, elements};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The nodes that start a function of its own, whose body runs later and not with the initializer.
const FUNCTIONS: [&str; 3] = ["anonymousFunction", "arrowFunctionDeclaration", "functionDeclaration"];

/// Whether the expression calls `inject()` when it runs, not counting the functions inside it.
fn calls_inject(node: &SyntaxNode) -> bool {
    if FUNCTIONS.contains(&node.kind.as_str()) {
        return false;
    }
    let is_call = node.kind == SINGLE
        && matches!(node.children.as_slice(), [callee, arguments]
            if arguments.kind == "arguments" && text(callee) == "inject");
    is_call || node.children.iter().any(calls_inject)
}

fn is_static(element: &SyntaxNode) -> bool {
    element.child(MEMBER)
        .and_then(|member| member.child("propertyMemberBase"))
        .is_some_and(|base| leaves(base).iter().any(|token| leaf_text(token) == "static"))
}

fn injects(element: &SyntaxNode) -> bool {
    element.child(MEMBER)
        .and_then(|member| member.child("initializer"))
        .is_some_and(calls_inject)
}

/// A field that calls `inject()` below another instance member of an Angular class: the fields
/// of a class are set in the order they are written, so a member above it runs before the
/// injection exists.
#[must_use]
pub fn late_injections(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    angular_classes(root)
        .into_iter()
        .flat_map(|class| {
            let mut other_before = false;
            let mut found = Vec::new();
            for element in elements(class).into_iter().filter(|element| !is_static(element)) {
                if injects(element) {
                    if other_before {
                        found.push(element.span);
                    }
                } else {
                    other_before = true;
                }
            }
            found
        })
        .collect()
}

/// Reports a key of the object of an Angular decorator that stands before a key the configured
/// order puts earlier, and with `allow_unconfigured` off a key the order does not list.
#[derive(Debug, Clone)]
pub struct SortedDecoratorKeysCheck {
    orders: Vec<(String, Vec<String>)>,
    allow_unconfigured: bool,
    message: String,
}

impl SortedDecoratorKeysCheck {
    /// The check over the order of each decorator, by decorator name.
    #[must_use]
    pub const fn new(orders: Vec<(String, Vec<String>)>, allow_unconfigured: bool, message: String) -> Self {
        Self { orders, allow_unconfigured, message }
    }

    fn keys_of(object: &SyntaxNode) -> Vec<(String, Span)> {
        object
            .children
            .iter()
            .filter(|part| part.kind == "propertyAssignment" || part.kind == "propertyShorthand")
            .filter_map(|part| {
                let name = part.child("propertyName").or_else(|| part.child("identifierOrKeyWord")).or_else(|| part.find_kind("identifier"))?;
                Some((text(name).trim_matches(['\'', '"']).to_owned(), name.span))
            })
            .collect()
    }

    fn misplaced(&self, order: &[String], object: &SyntaxNode) -> Vec<Span> {
        let mut highest = 0;
        let mut found = Vec::new();
        for (key, span) in Self::keys_of(object) {
            match order.iter().position(|listed| *listed == key) {
                Some(rank) if rank < highest => found.push(span),
                Some(rank) => highest = rank,
                None if !self.allow_unconfigured => found.push(span),
                None => {}
            }
        }
        found
    }
}

impl RuleCheck for SortedDecoratorKeysCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let class_decorators = visits(root, &|kind| kind == DECORATOR)
            .into_iter()
            .filter(|visit| visit.parent().is_some_and(|list| list.kind == "decoratorList"))
            .filter(|visit| visit.ancestors.iter().rev().nth(1).is_some_and(|owner| owner.kind == CLASS));
        class_decorators
            .filter_map(|visit| {
                let name = text(visit.node.find_kind("decoratorMemberExpression")?);
                let order = &self.orders.iter().find(|(known, _)| *known == name)?.1;
                let object = visit.node.find_kind("arguments")?.find_kind("objectLiteral")?;
                Some(self.misplaced(order, object))
            })
            .flatten()
            .map(|span| RuleMatch::at(span, self.message.clone()))
            .collect()
    }
}

/// The functions of `@angular/core` that run a function again when a signal it read changes.
const CONTEXTS: [&str; 3] = ["computed", "effect", "linkedSignal"];

/// The globals whose members and calls read no signal.
const STANDARD_GLOBALS: [&str; 9] =
    ["console", "Math", "JSON", "Number", "String", "Boolean", "Object", "Array", "Date"];

/// The kinds a function body may hold when it is known to read no signal.
const HARMLESS: [&str; 33] = [
    "functionBody", "sourceElements", "sourceElement", "statement", "expressionStatement",
    "expressionSequence", "returnStatement", "variableStatement", "variableDeclarationList",
    "variableDeclaration", "varModifier", "identifierOrKeyWord", "identifier", "identifierName",
    "ifStatement", "block", "statementList", "literal", "numericLiteral", "templateStringLiteral",
    "templateStringAtom", "arrayLiteral", "elementList", "arrayElement", "objectLiteral",
    "propertyAssignment", "propertyName", "argumentList", "argument", "arrowFunctionBody", "eos",
    "reservedWord", "arguments",
];

fn is_standard(callee: &SyntaxNode) -> bool {
    let name = text(callee);
    let root = name.split('.').next().unwrap_or_default();
    STANDARD_GLOBALS.contains(&root) && !name.contains('(')
}

/// Whether running the node reads no signal, as far as its own text shows: it holds literals,
/// bare names, operators and calls of the standard globals, and nothing else.
fn reads_nothing(node: &SyntaxNode) -> bool {
    if node.children.is_empty() {
        return !matches!(leaf_text(node), "this" | "new" | "await" | "yield" | "super" | "=>");
    }
    if FUNCTIONS.contains(&node.kind.as_str()) {
        return false;
    }
    let shape = node.children.as_slice();
    match (node.kind.as_str(), shape) {
        (SINGLE, [callee, arguments]) if arguments.kind == "arguments" => {
            is_standard(callee) && reads_nothing(arguments)
        }
        (SINGLE, [object, dot, _]) if matches!(leaf_text(dot), "." | "?.") => {
            is_standard(object) || object.kind == SINGLE && is_literal(object)
        }
        (SINGLE, [object, open, _, _]) if leaf_text(open) == "[" => is_standard(object),
        (SINGLE, _) => node.children.iter().all(reads_nothing),
        (kind, _) => HARMLESS.contains(&kind) && node.children.iter().all(reads_nothing),
    }
}

fn is_literal(node: &SyntaxNode) -> bool {
    matches!(node.children.as_slice(), [only] if only.kind == "literal" || only.kind == "arrayLiteral")
}

/// A call of `computed()`, `effect()` or `linkedSignal()` from `@angular/core` whose function
/// reads no signal, so nothing makes it run again.
#[must_use]
pub fn idle_reactive_contexts(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    let imported = core_imports(root);
    visits(root, &|kind| kind == SINGLE)
        .into_iter()
        .filter_map(|visit| {
            let [callee, arguments] = visit.node.children.as_slice() else { return None };
            let name = text(callee);
            if arguments.kind != "arguments" || !CONTEXTS.contains(&name.as_str()) || !imported.contains(&name) {
                return None;
            }
            let function = arguments.find_kind("anonymousFunction")?;
            let body = function.find_kind("arrowFunctionBody").or_else(|| function.child("functionBody"))?;
            let is_first = arguments.find_kind("argument").is_some_and(|first| first.child(SINGLE).is_some_and(|only| only.child("anonymousFunction").is_some()));
            (is_first && reads_nothing(body)).then_some(callee.span)
        })
        .collect()
}
