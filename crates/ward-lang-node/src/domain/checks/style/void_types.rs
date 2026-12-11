//! The void type checks of Biome: a value returned from a void function, and a void type in a
//! place where it reads as undefined.

use super::tree::{child_of_kind, has_child, has_token};
use std::ptr;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const ARGUMENT: &str = "expressionSequence";
const ANNOTATION: &str = "typeAnnotation";
const CALL_SIGNATURE: &str = "callSignature";
const TYPE: &str = "type_";
const VOID: &str = "void";

/// Reports a return with a value in a function whose declared return type is exactly void, at the
/// return statement. A bare return and a `return void expression` are not reported.
#[derive(Debug, Clone)]
pub struct VoidTypeReturnCheck {
    message: String,
}

/// A return whose value starts with the void operator.
fn void_argument(statement: &SyntaxNode) -> bool {
    statement
        .children
        .iter()
        .filter(|child| child.kind == ARGUMENT)
        .flat_map(|argument| argument.children.iter())
        .filter(|child| child.kind == "singleExpression")
        .any(|expression| has_token(expression, VOID))
}

fn is_function(node: &SyntaxNode) -> bool {
    matches!(
        node.kind.as_str(),
        "arrowFunctionDeclaration" | "anonymousFunction" | "generatorMethod"
    ) || has_child(node, CALL_SIGNATURE)
}

/// The return annotation: the function's own, or the one of its call signature.
fn annotation_child(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let owner = child_of_kind(node, CALL_SIGNATURE).unwrap_or(node);
    child_of_kind(owner, ANNOTATION)
}

fn is_void(annotation: &SyntaxNode) -> bool {
    annotation
        .children
        .iter()
        .filter(|child| child.kind == TYPE)
        .any(|type_| text(type_) == VOID)
}

/// The nearest function among the ancestors decides it.
fn enclosing_returns_void(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rev()
        .find(|node| is_function(node))
        .is_some_and(|function| annotation_child(function).is_some_and(is_void))
}

impl VoidTypeReturnCheck {
    /// The check with the message of each finding.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for VoidTypeReturnCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == "returnStatement")
            .into_iter()
            .filter(|visit| has_child(visit.node, ARGUMENT) && !void_argument(visit.node))
            .filter(|visit| enclosing_returns_void(&visit.ancestors))
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}

/// Reports a void type that sits in a union or outside a return type and a type parameter, at the
/// void. A void is fine as a return type, a type argument, a type parameter default, a function
/// type's result, a `this` parameter, or the check side of a conditional's extends.
#[derive(Debug, Clone)]
pub struct ConfusingVoidTypeCheck {
    message: String,
}

/// What one ancestor says of the void below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Context {
    Continue,
    Report,
    Silent,
}

const NO_REPORT_CONTEXTS: [&str; 4] = [
    "typeArgument",
    "typeArgumentList",
    "typeParameter",
    "functionType",
];
const SIGNATURES: [&str; 4] = [
    CALL_SIGNATURE,
    "arrowFunctionDeclaration",
    "anonymousFunction",
    "generatorMethod",
];

/// A type argument, a type parameter, a function type or a return annotation is silent.
fn silent(kind: &str, child: &SyntaxNode) -> bool {
    NO_REPORT_CONTEXTS.contains(&kind) || SIGNATURES.contains(&kind) && child.kind == ANNOTATION
}

/// The wrappers a void sits inside on its way to the place it is written.
fn transparent(kind: &str) -> bool {
    matches!(kind, ANNOTATION | TYPE | "primaryType")
}

fn this_parameter(parameter: &SyntaxNode) -> bool {
    parameter
        .children
        .iter()
        .filter(|child| child.kind == "identifierOrPattern")
        .any(|child| text(child) == "this")
}

/// The operand that follows the extends token of a conditional type.
fn is_extends_operand(conditional: &SyntaxNode, child: &SyntaxNode) -> bool {
    let children = &conditional.children;
    children
        .iter()
        .position(|candidate| ptr::eq(candidate, child))
        .is_some_and(|at| {
            at > 0
                && children[at - 1]
                    .fields
                    .get("text")
                    .is_some_and(|t| t == "extends")
        })
}

/// The operands of a union, nested unions flattened.
fn members<'t>(union: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    for child in union.children.iter().filter(|child| child.kind == "unionOrIntersectionOrPrimaryType") {
        if has_token(child, "|") {
            members(child, found);
        } else {
            found.push(child);
        }
    }
}

/// A union whose every operand is `void` or a generic type with `void` as an argument, such as
/// `Promise<void> | void`, the result of a function that may or may not be async.
fn only_void_and_generics_of_void(union: &SyntaxNode) -> bool {
    let mut found = Vec::new();
    members(union, &mut found);
    let holds = |member: &SyntaxNode, kind: &str| !visits(member, &|found| found == kind).is_empty();
    found.iter().all(|member| text(member) == VOID || holds(member, "typeGeneric") && visits(member, &|kind| kind == "predefinedType").iter().any(|visit| text(visit.node) == VOID))
}

fn context(node: &SyntaxNode, child: &SyntaxNode) -> Context {
    let kind = node.kind.as_str();
    if kind == "unionOrIntersectionOrPrimaryType" {
        return if has_token(node, "|") {
            if only_void_and_generics_of_void(node) { Context::Silent } else { Context::Report }
        } else {
            Context::Continue
        };
    }
    if silent(kind, child) {
        return Context::Silent;
    }
    match kind {
        "requiredParameter" if this_parameter(node) => Context::Silent,
        "requiredParameter" => Context::Report,
        "conditionalType" if is_extends_operand(node, child) => Context::Silent,
        "conditionalType" => Context::Continue,
        _ if transparent(kind) => Context::Continue,
        _ => Context::Report,
    }
}

/// Walks the ancestors outward: a union or an unknown place is confusing, a return is not.
fn confusing(void: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let mut child = void;
    for node in ancestors.iter().rev() {
        match context(node, child) {
            Context::Continue => child = node,
            found => return found == Context::Report,
        }
    }
    true
}

impl ConfusingVoidTypeCheck {
    /// The check with the message of each finding.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for ConfusingVoidTypeCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == "predefinedType")
            .into_iter()
            .filter(|visit| text(visit.node) == VOID && confusing(visit.node, &visit.ancestors))
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}
