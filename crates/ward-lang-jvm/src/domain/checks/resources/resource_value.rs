//! What the value of a resource declaration stands for, when nothing is opened for the method to
//! close: a stream or writer over memory, or a value an owner lends.
use crate::domain::checks::bindings::{Binding, plain_name, reassigned, resolve, unwrapped as uncast};
use crate::domain::types::held::{MEMORY_STREAMS, NATIVE_PACKAGES};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{ResultHolds, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";
/// How many wrappers of one expression are followed.
const NESTING: usize = 8;

/// Whether the declarator's value is a stream or writer over memory only.
pub(super) fn in_memory(declarator: &SyntaxNode, visit: &Visit<'_>, types: &UnitTypeFacts) -> bool {
    let method = visit
        .ancestors
        .iter()
        .rev()
        .find(|a| matches!(a.kind.as_str(), "methodDeclaration" | "constructorDeclaration"));
    let locals = method.map_or_else(Vec::new, |method| own_declarators(method));
    let depth = locals.len() + NESTING;
    value_of(declarator).is_some_and(|value| Memory { locals, types }.backed(value, depth))
}

/// Whether the value is one the method does not own: a parameter or a field, possibly cast, or
/// what a method that returns a field of its object gives.
pub(super) fn lent(declarator: &SyntaxNode, visit: &Visit<'_>, types: &UnitTypeFacts) -> bool {
    let Some(value) = value_of(declarator).map(uncast) else {
        return false;
    };
    if called(value) {
        return holds(value, types) == Some(ResultHolds::Owner);
    }
    let mut root = value;
    while let [target, dot, member] = root.children.as_slice()
        && text(dot) == "."
        && member.kind == "identifier"
    {
        root = uncast(target);
    }
    if text(root) == "this" {
        return true;
    }
    plain_name(root).is_some_and(|name| match resolve(visit, &name) {
        Some(Binding::Local { .. }) => false,
        Some(Binding::Parameter) => !given_again(visit, &name),
        Some(Binding::Field) | None => true,
    })
}

/// Whether the method, constructor or lambda around gives its parameter another value, which may
/// be a resource of its own.
fn given_again(visit: &Visit<'_>, name: &str) -> bool {
    visit
        .ancestors
        .iter()
        .rev()
        .find(|node| {
            matches!(node.kind.as_str(), "methodDeclaration" | "constructorDeclaration" | "lambdaExpression")
        })
        .is_some_and(|callable| reassigned(callable, name))
}

pub(super) fn value_of(declarator: &SyntaxNode) -> Option<&SyntaxNode> {
    declarator
        .children
        .last()
        .and_then(|init| init.children.first())
        .filter(|value| value.kind == EXPRESSION)
}

fn is_creation(expression: &SyntaxNode) -> bool {
    matches!(expression.children.as_slice(), [new, _] if text(new) == "new")
}

/// Whether the expression is a call of a method.
fn called(expression: &SyntaxNode) -> bool {
    expression.children.last().is_some_and(|c| c.kind == "methodCall")
}

fn holds(value: &SyntaxNode, types: &UnitTypeFacts) -> Option<ResultHolds> {
    types.call_target(&value.span).and_then(|target| target.body.result_holds)
}

/// The variable declarators of a method, those of the classes declared inside it left out: their
/// names are not in scope.
fn own_declarators(method: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    let mut pending = vec![method];
    while let Some(node) = pending.pop() {
        if node.kind == "variableDeclarator" {
            found.push(node);
        }
        pending.extend(node.children.iter().rev().filter(|c| c.kind != "classBody"));
    }
    found
}

/// The memory question over the locals of one method.
struct Memory<'a> {
    locals: Vec<&'a SyntaxNode>,
    types: &'a UnitTypeFacts,
}

impl<'a> Memory<'a> {
    /// Whether `value` is one of the memory streams, or wraps one: `new Wrapper(memory, ...)`, a
    /// method that returns it or wraps its argument, or a local that was given such a value. The
    /// `java.util.zip` and `jar` streams hold native memory of their own, so they are no wrapper
    /// here. `depth` bounds locals that are given each other.
    fn backed(&self, value: &'a SyntaxNode, depth: usize) -> bool {
        let value = uncast(value);
        let own = self.types.type_of(&value.span).map(|t| t.name.as_str());
        if own.is_some_and(|name| MEMORY_STREAMS.contains(&name)) {
            return true;
        }
        if self.native(value, own) {
            return false;
        }
        let call = is_creation(value) || called(value);
        let inner = match call.then(|| holds(value, self.types)).flatten() {
            Some(ResultHolds::Memory) => return true,
            Some(ResultHolds::Parameter(index)) => arguments(value).get(index).copied(),
            _ if is_creation(value) => arguments(value).first().copied(),
            _ if call => None,
            _ => self.given(value),
        };
        depth > 0 && inner.is_some_and(|inner| self.backed(inner, depth - 1))
    }

    fn native(&self, value: &SyntaxNode, own: Option<&str>) -> bool {
        let above = self
            .types
            .members_of(&value.span)
            .into_iter()
            .flat_map(|m| m.ancestors.iter().map(|a| a.name.as_str()));
        own.into_iter()
            .chain(above)
            .any(|name| NATIVE_PACKAGES.iter().any(|package| name.starts_with(package)))
    }

    /// The value the local that `value` names was given.
    fn given(&self, value: &SyntaxNode) -> Option<&'a SyntaxNode> {
        self.locals
            .iter()
            .find(|local| local.children.first().is_some_and(|id| text(id) == text(value)))
            .and_then(|local| value_of(local))
    }
}

/// The arguments of a creation or a call.
fn arguments(value: &SyntaxNode) -> Vec<&SyntaxNode> {
    let holder = match value.children.as_slice() {
        [new, creator] if text(new) == "new" => child(creator, "classCreatorRest"),
        _ => value.children.last(),
    };
    holder
        .and_then(|holder| child(holder, "arguments"))
        .and_then(|arguments| child(arguments, "expressionList"))
        .map(|list| list.children.iter().filter(|c| c.kind == EXPRESSION).collect())
        .unwrap_or_default()
}

fn child<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    node.children.iter().find(|c| c.kind == kind)
}
