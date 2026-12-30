//! Code that runs on another thread than the one that writes it: a lambda or an anonymous class
//! handed to a thread or an executor, which holds no lock of the code around it.
use super::call_exempt::{call_taking, called_name};
use super::support::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";

/// The calls that run their argument later, on a thread of their own choosing.
const DEFERRING: [&str; 7] = [
    "submit",
    "schedule",
    "scheduleAtFixedRate",
    "scheduleWithFixedDelay",
    "runAsync",
    "supplyAsync",
    "invokeLater",
];

/// The calls of a thread builder, such as `Thread.ofVirtual().start(task)`.
const THREAD_CALLS: [&str; 3] = ["startVirtualThread", "start", "unstarted"];

/// The index in `ancestors`, which run from the root, of the innermost lambda or anonymous class
/// body that is handed to another thread.
#[must_use]
pub fn innermost_handed_over(ancestors: &[&SyntaxNode]) -> Option<usize> {
    (0..ancestors.len()).rev().find(|at| {
        let node = ancestors[*at];
        match node.kind.as_str() {
            "lambdaExpression" => holder(&ancestors[..*at]).is_some_and(|value| runs_elsewhere(&value, &ancestors[..*at])),
            "classBody" => anonymous(&ancestors[..*at]).is_some_and(|value| runs_elsewhere(&value, &ancestors[..*at])),
            _ => false,
        }
    })
}

/// The `expression` that a lambda is, with the nodes above it.
fn holder<'a>(above: &[&'a SyntaxNode]) -> Option<Visit<'a>> {
    let at = above.iter().rposition(|node| node.kind == EXPRESSION)?;
    Some(unwrapped(Visit {
        node: above[at],
        ancestors: above[..at].to_vec(),
    }))
}

/// The outermost expression that only casts or parenthesizes the value at `visit`.
pub(super) fn unwrapped<'a>(visit: Visit<'a>) -> Visit<'a> {
    let mut ancestors = visit.ancestors;
    let mut node = visit.node;
    loop {
        let parens = ancestors.last().is_some_and(|parent| parent.kind == "primary" && parent.children.len() == 3);
        let wraps = if parens {
            ancestors.pop();
            ancestors.pop()
        } else {
            let cast = ancestors.last().is_some_and(|parent| parent.kind == EXPRESSION && parent.children.first().is_some_and(|c| c.kind == "'('"));
            if cast { ancestors.pop() } else { None }
        };
        let Some(outer) = wraps else {
            return Visit { node, ancestors };
        };
        node = outer;
    }
}

/// The `new ...` expression whose class body follows `above`.
fn anonymous<'a>(above: &[&'a SyntaxNode]) -> Option<Visit<'a>> {
    let creator = above.last().filter(|node| node.kind == "classCreatorRest")?;
    let at = above.iter().rposition(|node| node.kind == EXPRESSION && node.children.iter().any(|c| c.children.contains(creator)))?;
    Some(unwrapped(Visit {
        node: above[at],
        ancestors: above[..at].to_vec(),
    }))
}

/// The simple name of the class a `new` expression creates.
fn created(expression: &SyntaxNode) -> Option<String> {
    let creator = expression.children.iter().find(|c| c.kind == "creator")?;
    let name = creator.children.iter().find(|c| c.kind == "createdName")?;
    name.children.iter().rev().find(|c| c.kind == "identifier").map(text)
}

/// Whether the value of an expression is run by another thread: it is itself a new thread, it is
/// given to a call that defers it, or it is a local that is only ever given to one.
fn runs_elsewhere(value: &Visit<'_>, above: &[&SyntaxNode]) -> bool {
    if created(value.node).is_some_and(|name| name == "Thread" || name == "TimerTask") {
        return true;
    }
    if let Some(call) = call_taking(value) {
        return defers(call);
    }
    local_name(value).is_some_and(|name| only_deferred(&name, above))
}

fn defers(call: &SyntaxNode) -> bool {
    if created(call).is_some_and(|name| name == "Thread") {
        return true;
    }
    let Some(name) = called_name(call) else {
        return false;
    };
    let on_thread = call.children.first().map(text).is_some_and(|receiver| receiver == "Thread" || receiver.starts_with("Thread.of"));
    DEFERRING.contains(&name.as_str()) || (on_thread && THREAD_CALLS.contains(&name.as_str()))
}

/// The name of the local that the expression initializes.
fn local_name(value: &Visit<'_>) -> Option<String> {
    let mut up = value.ancestors.iter().rev();
    if up.next()?.kind != "variableInitializer" {
        return None;
    }
    let declarator = up.next()?;
    let local = value.ancestors.iter().any(|node| node.kind == "localVariableDeclaration");
    let id = declarator.children.iter().find(|c| c.kind == "variableDeclaratorId")?;
    local.then(|| text(id))
}

/// Whether every use of the local `name` in the method around it gives it to a deferring call.
fn only_deferred(name: &str, above: &[&SyntaxNode]) -> bool {
    let Some(method) = above.iter().rev().find(|node| node.kind == "methodDeclaration") else {
        return false;
    };
    let mut uses = 0;
    let mut deferred = 0;
    for node in all_descendants(method) {
        if is_use(node, name) {
            uses += 1;
        }
        if node.kind == EXPRESSION && (created(node).is_some() || called_name(node).is_some()) && defers(node) {
            deferred += super::call_exempt::arguments_of(node).iter().filter(|argument| text(argument) == name).count();
        }
    }
    uses > 0 && uses == deferred
}

/// Whether the node reads the variable `name`.
fn is_use(node: &SyntaxNode, name: &str) -> bool {
    node.kind == "primary" && matches!(node.children.as_slice(), [only] if only.kind == "identifier" && text(only) == name)
}
