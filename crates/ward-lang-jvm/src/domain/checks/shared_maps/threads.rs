//! Whether the code shows that threads can share the map of a field.
use super::super::jnodes::{holder_modifiers, kid, name};
use super::super::support::all_descendants;
use super::Subject;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

/// The annotations of a class that a container builds once and calls on the threads of requests.
const SINGLETONS: [&str; 8] =
    ["Component", "Service", "Controller", "RestController", "Repository", "Configuration", "Singleton", "ApplicationScoped"];
/// The supertypes whose objects run on more than one thread.
const THREADED: [&str; 5] = ["Runnable", "Callable", "Thread", "HttpServlet", "Filter"];
/// The types that only code with several threads names.
const CONCURRENT: [&str; 11] = [
    "Thread", "Executor", "ExecutorService", "ScheduledExecutorService", "Executors", "Lock", "ReentrantLock", "ReadWriteLock",
    "ReentrantReadWriteLock", "StampedLock", "CompletableFuture",
];

/// A static map is one for every thread; an instance map is shared when its class is a singleton of
/// a container, runs on threads, or uses `synchronized`, `volatile` or a concurrent type.
pub(super) fn shown(field: &Visit<'_>, subject: &Subject<'_>) -> bool {
    subject.is_static
        || field.ancestors.iter().any(|a| a.kind == "typeDeclaration" && singleton(a))
        || all_descendants(subject.body).into_iter().any(uses_threads)
        || threaded(field, subject)
}

fn singleton(declaration: &SyntaxNode) -> bool {
    holder_modifiers(declaration).iter().any(|m| {
        let written = m.trim_start_matches('@').split('(').next().unwrap_or_default();
        SINGLETONS.contains(&written.rsplit('.').next().unwrap_or_default())
    })
}

/// Whether the class that declares the field has a supertype of [`THREADED`].
fn threaded(field: &Visit<'_>, subject: &Subject<'_>) -> bool {
    let declaration = field.ancestors.iter().rev().find(|a| a.children.iter().any(|c| std::ptr::eq(c, subject.body)));
    declaration.is_some_and(|declaration| {
        declaration
            .children
            .iter()
            .filter(|c| matches!(c.kind.as_str(), "typeType" | "typeList"))
            .flat_map(all_descendants)
            .any(|n| n.kind.ends_with("IDENTIFIER") && THREADED.contains(&text(n).as_str()))
    })
}

fn uses_threads(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "'synchronized'" | "'volatile'" => true,
        "typeType" | "createdName" => CONCURRENT.contains(&text(node).split('<').next().unwrap_or_default().rsplit('.').next().unwrap_or_default()),
        _ => node.kind == "methodDeclaration" && name(node) == "run" && kid(node, "formalParameters").is_some_and(|p| p.children.len() == 2),
    }
}
