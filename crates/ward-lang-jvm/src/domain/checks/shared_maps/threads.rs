//! Whether the code shows that threads can share the map of a field.
use super::super::jnodes::{holder_modifiers, kid, kids, name};
use super::super::style_nodes::{TYPE_KINDS, call_name};
use super::super::support::all_descendants;
use super::Subject;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

/// The annotations of a class that a container builds once and calls on the threads of requests.
const SINGLETONS: [&str; 10] = [
    "Component", "Service", "Controller", "RestController", "Repository", "Configuration", "Singleton", "ApplicationScoped",
    "ControllerAdvice", "RestControllerAdvice",
];
/// The supertypes whose objects run on more than one thread.
const THREADED: [&str; 5] = ["Runnable", "Callable", "Thread", "HttpServlet", "Filter"];
/// The types that only code with several threads names.
const CONCURRENT: [&str; 13] = [
    "Thread", "ForkJoinPool", "ThreadPoolExecutor", "Executor", "ExecutorService", "ScheduledExecutorService", "Executors", "Lock", "ReentrantLock", "ReadWriteLock",
    "ReentrantReadWriteLock", "StampedLock", "CompletableFuture",
];

/// The annotations of a method that a container runs on a thread of its own.
const SCHEDULED: [&str; 2] = ["Async", "Scheduled"];
/// The types of a field that code with one thread has no use for; also every `Atomic*` and every
/// blocking queue.
const COMPANIONS: [&str; 3] = ["ConcurrentHashMap", "CountDownLatch", "Semaphore"];

/// A static map is one for every thread; an instance map is shared when its class is a singleton of
/// a container, runs on threads, or uses `synchronized`, `volatile` or a concurrent type. The
/// classes around the one of the field count too, without their other member types.
pub(super) fn shown(field: &Visit<'_>, subject: &Subject<'_>) -> bool {
    subject.is_static
        || field.ancestors.iter().any(|a| a.kind == "typeDeclaration" && singleton(a))
        || all_descendants(subject.body).into_iter().any(uses_threads)
        || subject.bodies.iter().any(|body| has_companion(body))
        || subject.bodies.iter().rev().skip(1).any(|body| around_uses_threads(body))
        || threaded(field, subject)
}

/// Whether a member of the class body, its member types apart, uses threads.
fn around_uses_threads(node: &SyntaxNode) -> bool {
    let member_type = node.kind == "classBodyDeclaration"
        && kid(node, "memberDeclaration").is_some_and(|member| member.children.iter().any(|c| TYPE_KINDS.contains(&c.kind.as_str())));
    !member_type && (uses_threads(node) || node.children.iter().any(around_uses_threads))
}

fn simple_type(written: &str) -> &str {
    written.split('<').next().unwrap_or_default().rsplit('.').next().unwrap_or_default()
}

fn has_companion(body: &SyntaxNode) -> bool {
    kids(body, "classBodyDeclaration")
        .into_iter()
        .filter_map(|member| kid(member, "memberDeclaration").and_then(|m| kid(m, "fieldDeclaration")))
        .filter_map(|field| kid(field, "typeType").map(text))
        .any(|ty| {
            let ty = simple_type(&ty);
            COMPANIONS.contains(&ty) || ty.starts_with("Atomic") || ty.ends_with("BlockingQueue") || ty.ends_with("BlockingDeque")
        })
}

fn annotated_to_run_apart(member: &SyntaxNode) -> bool {
    holder_modifiers(member).iter().any(|m| {
        let written = m.trim_start_matches('@').split('(').next().unwrap_or_default();
        SCHEDULED.contains(&written.rsplit('.').next().unwrap_or_default())
    })
}

/// The static methods of `Thread` that start one or build what starts one; the others, such as
/// `currentThread` and `sleep`, speak of the calling thread alone.
const STARTS: [&str; 3] = ["startVirtualThread", "ofVirtual", "ofPlatform"];

/// Whether the expression calls a static method of a concurrent type, such as `Executors`, that
/// shows a second thread.
fn calls_concurrent_type(node: &SyntaxNode) -> bool {
    let [receiver, dot, call] = node.children.as_slice() else { return false };
    if dot.kind != "'.'" || call.kind != "methodCall" {
        return false;
    }
    let receiver = text(receiver);
    let receiver = simple_type(&receiver);
    CONCURRENT.contains(&receiver) && (receiver != "Thread" || STARTS.contains(&call_name(call).as_str()))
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
        "typeType" | "createdName" => CONCURRENT.contains(&simple_type(&text(node))),
        "expression" => calls_concurrent_type(node),
        "methodCall" => call_name(node) == "parallelStream",
        "classBodyDeclaration" => annotated_to_run_apart(node),
        _ => node.kind == "methodDeclaration" && name(node) == "run" && kid(node, "formalParameters").is_some_and(|p| p.children.len() == 2),
    }
}
