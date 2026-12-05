//! The implicit reads of `this` in an extension function or a receiver lambda: an explicit
//! `this`, and a call without arguments to a name the file does not declare, which Kotlin
//! resolves on the receiver.

use super::calls::{OTHER_BODIES, arguments_of, name_of, receiver_of, starts_with_call};
use super::syntax::{child, parts, text};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{AccessKind, Span, SyntaxNode, VariableAccess};

/// The name of the receiver variable.
pub(super) const THIS: &str = "this";
/// The scope functions whose lambda takes the value as its receiver.
pub(super) const RECEIVER_FUNCTIONS: [&str; 3] = ["run", "with", "apply"];
const STANDARD: [&str; 31] = [
    "println",
    "print",
    "listOf",
    "mutableListOf",
    "setOf",
    "mutableSetOf",
    "mapOf",
    "mutableMapOf",
    "arrayOf",
    "emptyList",
    "emptyMap",
    "emptySet",
    "require",
    "check",
    "error",
    "lazy",
    "repeat",
    "run",
    "with",
    "let",
    "also",
    "apply",
    "takeIf",
    "takeUnless",
    "maxOf",
    "minOf",
    "readLine",
    "readln",
    "readlnOrNull",
    "TODO",
    "synchronized",
];

/// The names of the functions `tree` declares.
pub(super) fn functions(tree: &SyntaxNode) -> HashSet<String> {
    let mut names = HashSet::new();
    collect(tree, &mut names);
    names
}

fn collect(node: &SyntaxNode, names: &mut HashSet<String>) {
    if node.kind == "functionDeclaration"
        && let Some(name) = child(node, "identifier")
    {
        names.insert(text(name));
    }
    node.children.iter().for_each(|child| collect(child, names));
}

/// The implicit reads of the receiver in the body of `owner`.
pub(super) fn of(owner: &SyntaxNode, declared: &HashSet<String>) -> Vec<VariableAccess> {
    let mut reads = ThisReads {
        declared,
        reads: Vec::new(),
    };
    let receiver = if owner.kind == "functionDeclaration" {
        receiver_of(owner)
    } else {
        None
    };
    owner
        .children
        .iter()
        .for_each(|child| reads.walk(child, receiver, false));
    reads.reads
}

struct ThisReads<'a> {
    declared: &'a HashSet<String>,
    reads: Vec<VariableAccess>,
}

impl ThisReads<'_> {
    fn walk(&mut self, node: &SyntaxNode, receiver: Option<Span>, qualified: bool) {
        if OTHER_BODIES.contains(&node.kind.as_str()) {
            return;
        }
        match receiver {
            Some(lambda) if node.kind == "thisExpression" => self.reads.push(read(node.span, lambda)),
            _ if node.kind == "postfixUnaryExpression" => self.chain(node, receiver, qualified),
            _ => node
                .children
                .iter()
                .for_each(|child| self.walk(child, receiver, false)),
        }
    }

    fn chain(&mut self, node: &SyntaxNode, receiver: Option<Span>, qualified: bool) {
        let inner = parts(node);
        let Some((atom, operations)) = inner.split_first() else {
            return;
        };
        let name = name_of(atom);
        if name.is_empty() {
            self.walk(atom, receiver, false);
        } else if let Some(lambda) = receiver.filter(|_| {
            !qualified
                && starts_with_call(operations)
                && self.implicit(&name)
                && no_arguments(operations[0])
        }) {
            // The read sits on the call's parentheses, so a sanitizer around the call clears it.
            self.reads.push(read(operations[0].span, lambda));
        }
        let mut callee = name;
        for operation in operations {
            if child(operation, "memberAccessOperator").is_some() {
                if let Some(next) = child(operation, "postfixUnaryExpression") {
                    self.walk(next, receiver, true);
                }
            } else {
                self.operation(operation, &callee, receiver);
            }
            callee = String::new();
        }
    }

    fn operation(&mut self, operation: &SyntaxNode, callee: &str, receiver: Option<Span>) {
        let Some(suffix) = child(operation, "callSuffix") else {
            operation
                .children
                .iter()
                .for_each(|child| self.walk(child, receiver, false));
            return;
        };
        for part in parts(suffix) {
            let lambda = (part.kind == "annotatedLambda")
                .then(|| child(part, "functionLiteral"))
                .flatten();
            match lambda {
                None => self.walk(part, receiver, false),
                Some(lambda) => {
                    let scope = if RECEIVER_FUNCTIONS.contains(&callee) {
                        Some(lambda.span)
                    } else {
                        receiver
                    };
                    lambda
                        .children
                        .iter()
                        .for_each(|child| self.walk(child, scope, false));
                }
            }
        }
    }

    fn implicit(&self, name: &str) -> bool {
        !name.chars().next().is_some_and(char::is_uppercase)
            && !self.declared.contains(name)
            && !STANDARD.contains(&name)
    }
}

fn no_arguments(operation: &SyntaxNode) -> bool {
    child(operation, "callSuffix").is_none_or(|suffix| arguments_of(suffix).is_empty())
}

fn read(span: Span, lambda: Span) -> VariableAccess {
    VariableAccess {
        name: THIS.to_owned(),
        kind: AccessKind::Read,
        span,
        declaration: lambda,
    }
}
