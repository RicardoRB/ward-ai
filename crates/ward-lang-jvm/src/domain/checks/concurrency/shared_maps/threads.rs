//! Whether the code shows that threads can share the map of a field.
use crate::domain::checks::jnodes::{holder_modifiers, kids, name};
use crate::domain::checks::style_nodes::{TYPE_KINDS, call_name};
use crate::domain::checks::finder_checks::all_descendants;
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
/// The types of a field that code with one thread has no use for; also every `Atomic*`,
/// `Concurrent*` and `CopyOnWrite*`, and every blocking queue.
const COMPANIONS: [&str; 6] = ["CountDownLatch", "Semaphore", "CyclicBarrier", "Phaser", "LongAdder", "DoubleAdder"];
const COMPANION_STARTS: [&str; 3] = ["Atomic", "Concurrent", "CopyOnWrite"];
const COMPANION_ENDS: [&str; 2] = ["BlockingQueue", "BlockingDeque"];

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
        || is_one_object(field, subject)
}

/// The names of the static field or method that gives the one object of a class.
const ONE_OBJECT_FIELDS: [&str; 2] = ["instance", "singleton"];
const ONE_OBJECT_METHODS: [&str; 3] = ["getInstance", "instance", "get"];

/// Whether the class that declares the field has one object for the whole program: an enum, or a
/// class that the file creates once, for a static field of its own type. When it writes no
/// constructor, other files can create it too, so a name has to say that it has one object.
fn is_one_object(field: &Visit<'_>, subject: &Subject<'_>) -> bool {
    let Some(declaration) = declaration_of(field, subject) else { return false };
    if declaration.kind == "enumDeclaration" {
        return true;
    }
    let class = name(declaration);
    let (Some(file), Some(outer)) = (field.ancestors.first(), subject.bodies.first()) else { return false };
    let kept: Vec<&SyntaxNode> = all_descendants(outer).into_iter().filter_map(static_field).filter(|field| keeps_new(field, &class)).collect();
    if kept.is_empty() || all_descendants(file).into_iter().filter(|node| creates(node, &class)).count() > 1 {
        return false;
    }
    let members = kids(subject.body, "classBodyDeclaration");
    let constructors: Vec<_> = members.iter().filter(|member| is_constructor(member)).collect();
    if constructors.is_empty() {
        kept.into_iter().any(is_named_one_object) || members.iter().any(|member| gives_one_object(member, &class))
    } else {
        constructors.into_iter().all(|member| has_modifier(member, "private"))
    }
}

/// Whether the static field has the type of the class and starts empty or from `new` of it.
fn keeps_new(field: &SyntaxNode, class: &str) -> bool {
    field.child("typeType").is_some_and(|ty| simple_type(&text(ty)) == class)
        && declarators(field).into_iter().all(|declarator| {
            declarator.child("variableInitializer")
                .is_none_or(|value| value.child("expression").is_some_and(|value| text(value) == "null" || value.children.iter().any(|part| creates(part, class))))
        })
}

fn declarators(field: &SyntaxNode) -> Vec<&SyntaxNode> {
    field.child("variableDeclarators").map(|list| kids(list, "variableDeclarator")).unwrap_or_default()
}

/// Whether the node is what follows `new` in the creation of an object of the class.
fn creates(node: &SyntaxNode, class: &str) -> bool {
    node.kind == "creator" && node.child("createdName").is_some_and(|created| simple_type(&text(created)) == class)
}

fn is_named_one_object(field: &SyntaxNode) -> bool {
    declarators(field)
        .into_iter()
        .filter_map(|declarator| declarator.child("variableDeclaratorId").map(name))
        .any(|written| ONE_OBJECT_FIELDS.contains(&written.to_lowercase().as_str()))
}

/// Whether the member is a static method such as `getInstance` that returns the class.
fn gives_one_object(member: &SyntaxNode, class: &str) -> bool {
    member.child("memberDeclaration").and_then(|m| m.child("methodDeclaration")).is_some_and(|method| {
        ONE_OBJECT_METHODS.contains(&name(method).as_str()) && method.child("typeTypeOrVoid").is_some_and(|ty| simple_type(&text(ty)) == class)
    }) && has_modifier(member, "static")
}

/// The field that a member of a class declares with `static`.
fn static_field(member: &SyntaxNode) -> Option<&SyntaxNode> {
    let field = (member.kind == "classBodyDeclaration").then(|| member.child("memberDeclaration")).flatten().and_then(|m| m.child("fieldDeclaration"))?;
    has_modifier(member, "static").then_some(field)
}

fn is_constructor(member: &SyntaxNode) -> bool {
    member.child("memberDeclaration").is_some_and(|m| m.child("constructorDeclaration").is_some())
}

fn has_modifier(member: &SyntaxNode, written: &str) -> bool {
    holder_modifiers(member).iter().any(|modifier| modifier == written)
}

/// Whether a member of the class body, its member types apart, uses threads.
fn around_uses_threads(node: &SyntaxNode) -> bool {
    let member_type = node.kind == "classBodyDeclaration"
        && node.child("memberDeclaration").is_some_and(|member| member.children.iter().any(|c| TYPE_KINDS.contains(&c.kind.as_str())));
    !member_type && (uses_threads(node) || node.children.iter().any(around_uses_threads))
}

fn simple_type(written: &str) -> &str {
    written.split('<').next().unwrap_or_default().rsplit('.').next().unwrap_or_default()
}

/// Whether a field of the class body has a type of code with several threads, as declared or in
/// what its initializer creates, because the declared one is often `Map` or `Queue`. A static
/// field is one for every object, so it does not show that threads share one of them.
fn has_companion(body: &SyntaxNode) -> bool {
    kids(body, "classBodyDeclaration")
        .into_iter()
        .filter(|member| !has_modifier(member, "static"))
        .filter_map(|member| member.child("memberDeclaration").and_then(|m| m.child("fieldDeclaration")))
        .any(|field| field.child("typeType").is_some_and(|ty| is_companion(&text(ty))) || all_descendants(field).into_iter().any(creates_companion))
}

/// A type argument is left out: a map of `AtomicInteger` is often a counter of one thread.
fn creates_companion(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "createdName" => is_companion(&text(node)),
        "expression" => static_receiver(node).is_some_and(|(receiver, _)| is_companion(&receiver)),
        _ => false,
    }
}

fn is_companion(written: &str) -> bool {
    let ty = simple_type(written);
    COMPANIONS.contains(&ty) || COMPANION_STARTS.iter().any(|start| ty.starts_with(start)) || COMPANION_ENDS.iter().any(|end| ty.ends_with(end))
}

/// The text before the dot of a call, and the call.
fn static_receiver(node: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    let [receiver, dot, call] = node.children.as_slice() else { return None };
    (dot.kind == "'.'" && call.kind == "methodCall").then(|| (text(receiver), call))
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
    let Some((receiver, call)) = static_receiver(node) else { return false };
    let receiver = simple_type(&receiver);
    CONCURRENT.contains(&receiver) && (receiver != "Thread" || STARTS.contains(&call_name(call).as_str()))
}

fn singleton(declaration: &SyntaxNode) -> bool {
    holder_modifiers(declaration).iter().any(|m| {
        let written = m.trim_start_matches('@').split('(').next().unwrap_or_default();
        SINGLETONS.contains(&written.rsplit('.').next().unwrap_or_default())
    })
}

/// The declaration whose body declares the field.
fn declaration_of<'a>(field: &Visit<'a>, subject: &Subject<'_>) -> Option<&'a SyntaxNode> {
    field.ancestors.iter().rev().copied().find(|a| a.children.iter().any(|c| std::ptr::eq(c, subject.body)))
}

/// Whether the class that declares the field has a supertype of [`THREADED`].
fn threaded(field: &Visit<'_>, subject: &Subject<'_>) -> bool {
    declaration_of(field, subject).is_some_and(|declaration| {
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
        _ => node.kind == "methodDeclaration" && name(node) == "run" && node.child("formalParameters").is_some_and(|p| p.children.len() == 2),
    }
}
