//! Code that runs on another thread than the one that writes it: a lambda or an anonymous class
//! handed to a thread or an executor, which holds no lock of the code around it.
use crate::domain::checks::call_readers::{call_taking, called_name};
use crate::domain::checks::shadowing::{declared_types, redefines};
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";
/// The children of `(value)`.
const PARENTHESIZED: usize = 3;

/// The types whose `submit` and `schedule` run a task on a thread of theirs.
const EXECUTORS: [&str; 7] = [
    "ExecutorService",
    "ScheduledExecutorService",
    "ThreadPoolExecutor",
    "ScheduledThreadPoolExecutor",
    "ForkJoinPool",
    "CompletionService",
    "ExecutorCompletionService",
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
            "classBody" => in_run_method(&ancestors[*at..]) && anonymous(&ancestors[..*at]).is_some_and(|value| runs_elsewhere(&value, &ancestors[..*at])),
            _ => false,
        }
    })
}

/// Whether the code below a class body is in its `run` or `call`: the rest of the body, such as
/// an initializer block, runs on the thread that creates the object.
fn in_run_method(below: &[&SyntaxNode]) -> bool {
    below
        .iter()
        .find(|node| node.kind == "methodDeclaration")
        .is_some_and(|method| method.children.iter().any(|c| c.kind == "identifier" && matches!(text(c).as_str(), "run" | "call")))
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
        let parens = ancestors.last().is_some_and(|parent| parent.kind == "primary" && parent.children.len() == PARENTHESIZED);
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
    let Some(&root) = above.first() else {
        return false;
    };
    if is_new_thread(root, value.node) {
        return !run_here(value, above);
    }
    if let Some(call) = call_taking(value) {
        let at = value.ancestors.iter().rposition(|node| std::ptr::eq(*node, call));
        let made = at.map(|at| unwrapped(Visit { node: call, ancestors: value.ancestors[..at].to_vec() }));
        return defers(root, call) && made.is_none_or(|made| !is_new_thread(root, call) || !run_here(&made, above));
    }
    local_name(value).is_some_and(|name| only_deferred(&name, above))
}

fn is_new_thread(root: &SyntaxNode, expression: &SyntaxNode) -> bool {
    created(expression).is_some_and(|name| {
        (name == "Thread" && !redefines(root, &name, &["java.lang"])) || (name == "TimerTask" && !redefines(root, &name, &["java.util"]))
    })
}

/// Whether the new thread or task is also run by the thread that makes it: `new Thread(task).run()`,
/// also behind a local.
fn run_here(value: &Visit<'_>, above: &[&SyntaxNode]) -> bool {
    let direct = crate::domain::checks::call_readers::call_on(value).is_some_and(|call| called_name(call).as_deref() == Some("run"));
    let Some(name) = local_name(value) else {
        return direct;
    };
    let call = format!("{name}.run()");
    let method = above.iter().rev().find(|node| node.kind == "methodDeclaration");
    direct || method.is_some_and(|method| all_descendants(method).iter().any(|node| node.kind == EXPRESSION && text(node) == call))
}

/// Whether the call runs its argument on another thread, going by the class it is called on: a
/// method of the same name on anything else may run it at once.
fn defers(root: &SyntaxNode, call: &SyntaxNode) -> bool {
    if is_new_thread(root, call) {
        return true;
    }
    let Some(name) = called_name(call) else {
        return false;
    };
    let receiver = call.children.first().filter(|c| c.kind == EXPRESSION).map(text).unwrap_or_default();
    let library = |class: &str, package: &str| {
        (receiver == class || receiver == format!("{package}.{class}")) && !redefines(root, class, &[package])
    };
    match name.as_str() {
        "runAsync" | "supplyAsync" => library("CompletableFuture", "java.util.concurrent"),
        "invokeLater" => library("SwingUtilities", "javax.swing") || library("EventQueue", "java.awt"),
        "submit" | "schedule" | "scheduleAtFixedRate" | "scheduleWithFixedDelay" => is_executor(root, &receiver),
        _ => {
            THREAD_CALLS.contains(&name.as_str())
                && (receiver == "Thread" || receiver.starts_with("Thread.of"))
                && !redefines(root, "Thread", &["java.lang"])
        }
    }
}

/// Whether the receiver is an executor of `java.util.concurrent`: made by `Executors`, or a
/// variable declared as one.
fn is_executor(root: &SyntaxNode, receiver: &str) -> bool {
    if receiver.starts_with("Executors.") || receiver == "ForkJoinPool.commonPool()" {
        return !redefines(root, "Executors", &["java.util.concurrent"]);
    }
    let types = declared_types(root, receiver.strip_prefix("this.").unwrap_or(receiver));
    !types.is_empty()
        && types
            .iter()
            .all(|ty| EXECUTORS.contains(&ty.as_str()) && !redefines(root, ty, &["java.util.concurrent"]))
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
        if node.kind == EXPRESSION && (created(node).is_some() || called_name(node).is_some()) && above.first().is_some_and(|root| defers(root, node)) {
            deferred += crate::domain::checks::call_readers::arguments_of(node).iter().filter(|argument| text(argument) == name).count();
        }
    }
    uses > 0 && uses == deferred
}

/// Whether the node reads the variable `name`.
fn is_use(node: &SyntaxNode, name: &str) -> bool {
    node.kind == "primary" && matches!(node.children.as_slice(), [only] if only.kind == "identifier" && text(only) == name)
}
