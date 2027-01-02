//! Code that runs inside a `doPrivileged` call: the lambda or anonymous action given to it, also
//! behind a local, and a private method that only such code calls.
use crate::domain::checks::calls::call_exempt::{call_taking, called_name};
use crate::domain::checks::handed_over::unwrapped;
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::scope::library_type;
use crate::domain::checks::finder_checks::all_descendants;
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
    // A lambda or method nested in an action may be handed out and run after it, so only the
    // innermost function around the code counts.
    let function = ancestors
        .iter()
        .rposition(|node| matches!(node.kind.as_str(), "lambdaExpression" | "methodDeclaration" | "constructorDeclaration"));
    match function {
        Some(at) if action_at(ancestors, at) => true,
        Some(at) if ancestors[at].kind == "methodDeclaration" => only_called_privileged(root, ancestors, depth),
        _ => false,
    }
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
    let run = method.children.iter().any(|c| c.kind == "identifier" && text(c) == "run")
        && method.children.iter().any(|c| c.kind == "formalParameters" && c.children.len() == 2);
    let body = ancestors[..at].iter().rposition(|node| node.kind == "classBody")?;
    let creator = ancestors[..body].last().filter(|node| node.kind == "classCreatorRest")?;
    let new = ancestors[..body]
        .iter()
        .rposition(|node| node.kind == EXPRESSION && node.children.iter().any(|c| c.children.contains(creator)))?;
    run.then_some(new)
}

/// Whether the expression is given to `doPrivileged`, directly or as a local that only it reads.
fn is_action(value: &Visit<'_>) -> bool {
    let Some(&root) = value.ancestors.first() else {
        return false;
    };
    if let Some(call) = call_taking(value) {
        return is_privileged_call(root, call);
    }
    local_only_privileged(root, value)
}

/// `AccessController.doPrivileged` of `java.security`, also statically imported. A method of that
/// name of the project grants nothing, so the file has to say that the name is the library's.
fn is_privileged_call(root: &SyntaxNode, call: &SyntaxNode) -> bool {
    let named = called_name(call)
        .or_else(|| call.children.first().filter(|c| c.kind == "methodCall").and_then(|c| c.children.first()).map(text))
        .filter(|name| name == "doPrivileged" || name == "doPrivilegedWithCombiner");
    let Some(name) = named else {
        return false;
    };
    match call.children.first().filter(|c| c.kind == EXPRESSION) {
        Some(receiver) => match text(receiver).as_str() {
            "java.security.AccessController" => true,
            "AccessController" => library_type(root, "AccessController", "java.security.AccessController"),
            _ => false,
        },
        None => statically_imported(root, &name) && !may_be_a_member(root, &name),
    }
}

fn statically_imported(root: &SyntaxNode, name: &str) -> bool {
    all_descendants(root).iter().any(|node| {
        let written = text(node);
        node.kind == "importDeclaration"
            && written.starts_with("importstaticjava.security.AccessController.")
            && (written.ends_with(&format!(".{name};")) || written.ends_with(".*;"))
    })
}

/// Whether an unqualified `name(..)` of the file may call a method of the project, which shadows a
/// static import: one the file declares, or one a base class can pass down.
fn may_be_a_member(root: &SyntaxNode, name: &str) -> bool {
    all_descendants(root).iter().any(|node| match node.kind.as_str() {
        "methodDeclaration" | "interfaceCommonBodyDeclaration" => kid(node, "identifier").is_some_and(|id| text(id) == name),
        "classDeclaration" | "interfaceDeclaration" => has_base(node),
        "creator" => anonymous_subtype(node),
        _ => false,
    })
}

/// Supertypes of the JDK that pass down no method of a `doPrivileged` name.
const WITHOUT_SUCH_METHODS: [&str; 5] = ["Object", "PrivilegedAction", "PrivilegedExceptionAction", "Runnable", "Serializable"];

fn has_base(declaration: &SyntaxNode) -> bool {
    let lists = kids(declaration, "typeList");
    kids(declaration, "typeType")
        .into_iter()
        .chain(lists.iter().flat_map(|list| kids(list, "typeType")))
        .any(|base| !passes_nothing_down(&text(base)))
}

fn anonymous_subtype(creator: &SyntaxNode) -> bool {
    let anonymous = kid(creator, "classCreatorRest").is_some_and(|rest| kid(rest, "classBody").is_some());
    anonymous && kid(creator, "createdName").is_some_and(|created| !passes_nothing_down(&text(created)))
}

fn passes_nothing_down(written: &str) -> bool {
    let raw = written.split('<').next().unwrap_or(written);
    let simple = raw.rsplit('.').next().unwrap_or(raw);
    WITHOUT_SUCH_METHODS.contains(&simple)
}

fn local_only_privileged(root: &SyntaxNode, value: &Visit<'_>) -> bool {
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
    local && method.is_some_and(|method| only_given_to_privileged(root, method, &name))
}

fn only_given_to_privileged(root: &SyntaxNode, method: &SyntaxNode, name: &str) -> bool {
    let nodes = all_descendants(method);
    let uses = nodes
        .iter()
        .filter(|node| node.kind == "primary" && matches!(node.children.as_slice(), [only] if only.kind == "identifier" && text(only) == name))
        .count();
    let given: usize = nodes
        .iter()
        .filter(|node| node.kind == EXPRESSION && is_privileged_call(root, node))
        .map(|call| crate::domain::checks::calls::call_exempt::arguments_of(call).iter().filter(|a| text(a) == name).count())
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
        .any(|holder| crate::domain::checks::jnodes::holder_modifiers(holder).iter().any(|word| word == "private"));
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
