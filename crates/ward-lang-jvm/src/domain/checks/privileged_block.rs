//! Code that runs inside a `doPrivileged` call: the lambda or anonymous action given to it, also
//! behind a local, and a private method that only such code calls.
use super::call_exempt::{call_taking, called_name};
use super::handed_over::{innermost_handed_over, unwrapped};
use super::support::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const EXPRESSION: &str = "expression";

/// How many private methods are followed from a call to its callers.
const DEPTH: usize = 4;

/// Whether the node at `visit` runs inside a `doPrivileged` call on every path the file shows.
#[must_use]
pub fn privileged(root: &SyntaxNode, visit: &Visit<'_>) -> bool {
    inside(root, &visit.ancestors, DEPTH)
}

fn inside(root: &SyntaxNode, ancestors: &[&SyntaxNode], depth: usize) -> bool {
    // Code that another thread runs has its own stack, whatever surrounds it here.
    let from = innermost_handed_over(ancestors).map_or(0, |at| at + 1);
    let in_action = (from..ancestors.len()).any(|at| action_at(ancestors, at));
    in_action || (from == 0 && only_called_privileged(root, ancestors, depth))
}

/// Whether the node at `at` is a lambda, or a `run` of an anonymous class, that is the action of a
/// `doPrivileged` call.
fn action_at(ancestors: &[&SyntaxNode], at: usize) -> bool {
    let value = match ancestors[at].kind.as_str() {
        "lambdaExpression" => ancestors[..at].iter().rposition(|node| node.kind == EXPRESSION),
        "methodDeclaration" => anonymous_of(ancestors, at),
        _ => None,
    };
    value.is_some_and(|index| {
        let visit = unwrapped(Visit {
            node: ancestors[index],
            ancestors: ancestors[..index].to_vec(),
        });
        is_action(&visit)
    })
}

/// The index of the `new` expression whose anonymous class declares the `run` at `at`.
fn anonymous_of(ancestors: &[&SyntaxNode], at: usize) -> Option<usize> {
    let method = ancestors[at];
    let run = method.children.iter().any(|c| c.kind == "identifier" && text(c) == "run");
    let body = ancestors[..at].iter().rposition(|node| node.kind == "classBody")?;
    let creator = ancestors[..body].last().filter(|node| node.kind == "classCreatorRest")?;
    let new = ancestors[..body]
        .iter()
        .rposition(|node| node.kind == EXPRESSION && node.children.iter().any(|c| c.children.contains(creator)))?;
    run.then_some(new)
}

/// Whether the expression is given to `doPrivileged`, directly or as a local that only it reads.
fn is_action(value: &Visit<'_>) -> bool {
    if let Some(call) = call_taking(value) {
        return is_privileged_call(call);
    }
    local_only_privileged(value)
}

fn is_privileged_call(call: &SyntaxNode) -> bool {
    called_name(call).is_some_and(|name| name == "doPrivileged" || name == "doPrivilegedWithCombiner")
}

fn local_only_privileged(value: &Visit<'_>) -> bool {
    let mut up = value.ancestors.iter().rev();
    if up.next().is_none_or(|node| node.kind != "variableInitializer") {
        return false;
    }
    let Some(id) = up.next().and_then(|d| d.children.iter().find(|c| c.kind == "variableDeclaratorId")) else {
        return false;
    };
    let local = value.ancestors.iter().any(|node| node.kind == "localVariableDeclaration");
    let method = value.ancestors.iter().rev().find(|node| node.kind == "methodDeclaration");
    let name = text(id);
    local && method.is_some_and(|method| only_given_to_privileged(method, &name))
}

fn only_given_to_privileged(method: &SyntaxNode, name: &str) -> bool {
    let nodes = all_descendants(method);
    let uses = nodes
        .iter()
        .filter(|node| node.kind == "primary" && matches!(node.children.as_slice(), [only] if only.kind == "identifier" && text(only) == name))
        .count();
    let given: usize = nodes
        .iter()
        .filter(|node| node.kind == EXPRESSION && is_privileged_call(node))
        .map(|call| super::call_exempt::arguments_of(call).iter().filter(|a| text(a) == name).count())
        .sum();
    uses > 0 && uses == given
}

/// Whether the innermost method is private, is called, and every call of its name runs privileged.
fn only_called_privileged(root: &SyntaxNode, ancestors: &[&SyntaxNode], depth: usize) -> bool {
    let Some(at) = ancestors.iter().rposition(|node| node.kind == "methodDeclaration") else {
        return false;
    };
    // Modifiers stand on the `classBodyDeclaration` two levels above the method.
    let private = ancestors[..at]
        .iter()
        .rev()
        .take(2)
        .any(|holder| super::jnodes::holder_modifiers(holder).iter().any(|word| word == "private"));
    let Some(name) = ancestors[at].children.iter().find(|c| c.kind == "identifier").map(text) else {
        return false;
    };
    let Some(depth) = depth.checked_sub(1).filter(|_| private) else {
        return false;
    };
    let referenced = all_descendants(root)
        .iter()
        .any(|node| node.children.iter().any(|c| c.kind == "'::'") && node.children.last().is_some_and(|last| text(last) == name));
    if referenced {
        return false;
    }
    let calls: Vec<Visit<'_>> = visits(root, &|kind| kind == "methodCall")
        .into_iter()
        .filter(|call| call.node.children.iter().any(|c| c.kind == "identifier" && text(c) == name))
        .collect();
    !calls.is_empty() && calls.iter().all(|call| inside(root, &call.ancestors, depth))
}
