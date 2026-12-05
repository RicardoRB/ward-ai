//! Kotlin calls: the name a chain starts with, the arguments of a call, and the parts of a
//! statement that the lowering lowers on their own (lambdas and control constructs).

use super::syntax::{child, children, parts, text, unwrap, without_at};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const LAMBDA: &str = "functionLiteral";
const POSTFIX: &str = "postfixUnaryExpression";
const CALL_SUFFIX: &str = "callSuffix";
const CONTROL: [&str; 3] = ["ifExpression", "whenExpression", "tryExpression"];
const OPERATORS: [&str; 3] = ["conjunction", "disjunction", "elvisExpression"];

/// The kinds of the bodies a body holds, which the lowering of the outer body skips.
pub(super) const OTHER_BODIES: [&str; 8] = [
    "functionDeclaration",
    "classDeclaration",
    "objectDeclaration",
    "objectLiteral",
    "companionObject",
    "secondaryConstructor",
    "anonymousInitializer",
    "typeAlias",
];

/// `written` without its trailing `?` marks.
pub(super) fn erased_nullability(written: &str) -> String {
    written.trim_end_matches('?').to_owned()
}

/// The type an expression creates by calling a capitalized name, empty when it creates none.
pub(super) fn created_type(expression: &SyntaxNode) -> String {
    let name = called_name(expression);
    if name.chars().next().is_some_and(char::is_uppercase) {
        name
    } else {
        String::new()
    }
}

/// The name an expression calls when it is `name(...)` alone.
pub(super) fn called_name(expression: &SyntaxNode) -> String {
    let value = unwrap(expression);
    let inner = parts(value);
    if value.kind != POSTFIX || inner.len() != 2 || !starts_with_call(&inner[1..]) {
        return String::new();
    }
    name_of(inner[0])
}

/// Whether the first of `operations` is a call.
pub(super) fn starts_with_call(operations: &[&SyntaxNode]) -> bool {
    operations
        .first()
        .is_some_and(|first| child(first, CALL_SUFFIX).is_some())
}

/// The simple name an atom is, empty when it is something else.
pub(super) fn name_of(atom: &SyntaxNode) -> String {
    let inner = parts(atom);
    if atom.kind == "atomicExpression" && inner.len() == 1 && inner[0].kind == "simpleIdentifier" {
        text(inner[0])
    } else {
        String::new()
    }
}

/// The Java getter a Kotlin property read calls.
pub(super) fn java_getter(name: &str) -> String {
    let is_form = name.len() > 2
        && name.starts_with("is")
        && name.chars().nth(2).is_some_and(char::is_uppercase);
    if is_form {
        return name.to_owned();
    }
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        format!("get{}{}", first.to_uppercase(), chars.as_str())
    })
}

/// Whether calling `name` on `qualifier` creates an object.
pub(super) fn is_constructor(name: &str, qualifier: &str) -> bool {
    let package = qualifier.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && qualifier
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.');
    name.chars().next().is_some_and(char::is_uppercase) && (qualifier.is_empty() || package)
}

/// The argument expressions of a call suffix.
pub(super) fn arguments_of(suffix: &SyntaxNode) -> Vec<&SyntaxNode> {
    child(suffix, "valueArguments").map_or_else(Vec::new, |arguments| {
        children(arguments, "valueArgument")
            .into_iter()
            .filter_map(|argument| child(argument, "expression"))
            .collect()
    })
}

/// The span of the receiver an extension function declares, if it declares one.
pub(super) fn receiver_of(function: &SyntaxNode) -> Option<Span> {
    let inner = parts(function);
    for index in 1..inner.len() {
        let part = inner[index];
        if part.kind == "identifier" {
            return None;
        }
        if part.children.is_empty() && super::syntax::token_text(part) == "." {
            return Some(inner[index - 1].span);
        }
    }
    None
}

/// A part of a statement lowered before the statement: a lambda passed to a call, or a control
/// construct.
#[derive(Debug, Clone)]
pub(super) struct Split<'a> {
    pub(super) node: &'a SyntaxNode,
    /// The function the lambda is passed to, empty for a construct.
    pub(super) callee: String,
    /// The label written on the lambda, empty when it has none.
    pub(super) label: String,
    /// The receiver of the call the lambda is passed to, when it has one.
    pub(super) receiver: Option<Span>,
}

impl PartialEq for Split<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.node, other.node)
            && self.callee == other.callee
            && self.label == other.label
            && self.receiver == other.receiver
    }
}

impl Split<'_> {
    pub(super) fn is_lambda(&self) -> bool {
        self.node.kind == LAMBDA
    }

    pub(super) const fn span(&self) -> Span {
        self.node.span
    }
}

/// Whether `node` is a construct the lowering splits the flow at.
pub(super) fn is_construct(node: &SyntaxNode) -> bool {
    CONTROL.contains(&node.kind.as_str())
        || OPERATORS.contains(&node.kind.as_str()) && parts(node).len() > 1
}

/// The splits of `statement`, in source order.
pub(super) fn splits(statement: &SyntaxNode) -> Vec<Split<'_>> {
    let mut found = Vec::new();
    if statement.kind == POSTFIX {
        chain(statement, None, &mut found);
    } else {
        statement.children.iter().for_each(|child| walk(child, &mut found));
    }
    found
}

fn walk<'a>(node: &'a SyntaxNode, found: &mut Vec<Split<'a>>) {
    if OTHER_BODIES.contains(&node.kind.as_str()) {
        return;
    }
    if node.kind == LAMBDA || is_construct(node) {
        found.push(Split {
            node,
            callee: String::new(),
            label: String::new(),
            receiver: None,
        });
    } else if node.kind == POSTFIX {
        chain(node, None, found);
    } else {
        node.children.iter().for_each(|child| walk(child, found));
    }
}

fn chain<'a>(node: &'a SyntaxNode, start: Option<Span>, found: &mut Vec<Split<'a>>) {
    let inner = parts(node);
    let Some((atom, operations)) = inner.split_first() else {
        return;
    };
    let origin = start.unwrap_or(node.span);
    let mut callee = name_of(atom);
    if callee.is_empty() {
        walk(atom, found);
    }
    for operation in operations {
        if let Some(suffix) = child(operation, CALL_SUFFIX) {
            let written = start.map(|_| before(origin, atom.span));
            call_suffix(suffix, &callee, written, found);
        } else if child(operation, "memberAccessOperator").is_some() {
            if let Some(next) = child(operation, POSTFIX) {
                chain(next, Some(origin), found);
            }
        } else {
            operation.children.iter().for_each(|child| walk(child, found));
        }
        callee = String::new();
    }
}

fn call_suffix<'a>(
    suffix: &'a SyntaxNode,
    callee: &str,
    written: Option<Span>,
    found: &mut Vec<Split<'a>>,
) {
    let receiver = written.or_else(|| with_receiver(suffix, callee));
    for part in parts(suffix) {
        if part.kind == "annotatedLambda" {
            if let Some(lambda) = child(part, LAMBDA) {
                let label = child(part, "labelDefinition")
                    .map_or_else(String::new, |mark| without_at(&text(mark)));
                found.push(Split {
                    node: lambda,
                    callee: callee.to_owned(),
                    label,
                    receiver,
                });
            }
        } else {
            walk(part, found);
        }
    }
}

fn with_receiver(suffix: &SyntaxNode, callee: &str) -> Option<Span> {
    let arguments = arguments_of(suffix);
    (callee == "with")
        .then(|| arguments.first().map(|first| first.span))
        .flatten()
}

fn before(first: Span, last: Span) -> Span {
    super::syntax::span(
        (first.start_line(), first.start_column(), first.start_offset()),
        (last.start_line(), last.start_column(), last.start_offset()),
        first,
    )
}
