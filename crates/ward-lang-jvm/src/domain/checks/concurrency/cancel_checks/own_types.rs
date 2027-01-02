//! A `cancel` of a type that the file declares and that is shown to be no `Future`: a method of that
//! type, which says nothing about a thread. The type of the receiver is the one its declaration
//! writes, and "no future" has to be shown for every type it extends or implements: a type of the
//! file, or one of the JDK that is none. A type the file does not tell about keeps the finding.
use crate::domain::checks::bindings::{Binding, plain_name, reassigned, resolve};
use crate::domain::checks::jnodes::{imported, kids, name, type_text};
use crate::domain::checks::concurrency::shared_maps::type_named;
use crate::domain::checks::style_nodes::{TYPE_KINDS, call_name, call_on, unparenthesized};
use super::{DEPTH, declares, field_declaration, initial_values, is_final, local_declaration, parameter_declaration};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

const CANCEL: &str = "cancel";
const BODIES: [&str; 4] = ["classBody", "enumBodyDeclarations", "recordBody", "interfaceBody"];
const BLOCKS: [&str; 3] = ["block", "switchBlockStatementGroup", "switchRuleOutcome"];
/// The types of the JDK that are a future, or that one is commonly held as.
const FUTURES: [&str; 11] = [
    "Future", "RunnableFuture", "ScheduledFuture", "RunnableScheduledFuture", "FutureTask", "CompletableFuture", "CompletionStage",
    "ForkJoinTask", "RecursiveTask", "RecursiveAction", "CountedCompleter",
];
/// Types of `java.lang` that a type may extend or implement; none is a future.
const JAVA_LANG: [&str; 18] = [
    "Object", "Thread", "Runnable", "Record", "Enum", "Number", "Throwable", "Exception", "RuntimeException", "Error", "Comparable",
    "Cloneable", "AutoCloseable", "Iterable", "Appendable", "Readable", "CharSequence", "ThreadLocal",
];

/// What the file says a written type name stands for.
enum Named<'a> {
    /// A type that the file declares.
    Declared(&'a SyntaxNode),
    /// A name from outside the file, as written.
    Outside(String),
    /// A type parameter, or a type the file declares only in part.
    Unknown,
}

/// Whether the `cancel` of `call` is a method of a type of the file that is no future.
pub(super) fn no_future(call: &Visit<'_>) -> bool {
    let Some(parent) = call.parent() else { return false };
    match call_on(parent) {
        Some((receiver, _)) if text(receiver) != "this" => value(call, receiver, DEPTH),
        Some(_) => own_cancel(call, true),
        None => parent.children.len() == 1 && own_cancel(call, false),
    }
}

/// Whether the expression, read at the place of `at`, has a type of the file that is no future.
fn value(at: &Visit<'_>, expression: &SyntaxNode, depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else { return false };
    let expression = unparenthesized(expression);
    if let Some(written) = plain_name(expression) {
        return named_value(at, &written, depth);
    }
    match expression.children.as_slice() {
        [open, ty, close, _] if open.kind == "'('" && close.kind == "')'" => is_own(&at.ancestors, ty),
        [new, creator] if new.kind == "'new'" => creates_own(at, creator),
        [only] if only.kind == "methodCall" => returned(at, &call_name(only)),
        [receiver, dot, selected] if dot.kind == "'.'" && text(receiver) == "this" => match selected.kind.as_str() {
            "identifier" => field_value(at, &text(selected), depth),
            "methodCall" => returned(at, &call_name(selected)),
            _ => false,
        },
        _ => false,
    }
}

fn creates_own(at: &Visit<'_>, creator: &SyntaxNode) -> bool {
    let object = creator.child("classCreatorRest").is_some();
    object && creator.child("createdName").is_some_and(|created| is_own(&at.ancestors, created))
}

fn named_value(at: &Visit<'_>, written: &str, depth: usize) -> bool {
    match resolve(at, written) {
        Some(Binding::Local { value: given, scope }) => {
            let declared = local_declaration(scope, written, at).and_then(|d| d.child("typeType"));
            declared.is_some_and(|ty| is_own(&at.ancestors, ty))
                || given.is_some_and(|given| !reassigned(scope, written) && value(at, given, depth))
        }
        Some(Binding::Parameter) => bound_declaration(at, written).is_some_and(|(index, declaration)| {
            declaration.child("typeType").is_some_and(|ty| is_own(&at.ancestors[..=index], ty))
        }),
        Some(Binding::Field) => field_value(at, written, depth),
        None => false,
    }
}

/// The nearest declaration of a parameter or of the variable of a `for` over elements.
fn bound_declaration<'a>(at: &Visit<'a>, written: &str) -> Option<(usize, &'a SyntaxNode)> {
    let looped = at.ancestors.iter().enumerate().rev().find_map(|(index, a)| {
        let each = a.child("forControl").and_then(|control| control.child("enhancedForControl"))?;
        declares(each, written).then_some((index, each))
    });
    looped.into_iter().chain(parameter_declaration(at, written)).max_by_key(|(index, _)| *index)
}

fn field_value(at: &Visit<'_>, written: &str, depth: usize) -> bool {
    let Some((index, member, field)) = field_declaration(at, written) else { return false };
    field.child("typeType").is_some_and(|ty| is_own(&at.ancestors[..=index], ty))
        || (is_final(member) && initial_values(field, written).any(|given| value(at, given, depth)))
}

/// Whether every method `called` of the nearest type around that declares one has a written return
/// type of the file that is no future.
fn returned(at: &Visit<'_>, called: &str) -> bool {
    let bodies = at.ancestors.iter().enumerate().rev().filter(|(_, a)| BODIES.contains(&a.kind.as_str()));
    for (index, body) in bodies {
        let methods = methods_named(body, called);
        if !methods.is_empty() {
            return methods.iter().all(|method| {
                let ty = method.child("typeTypeOrVoid").and_then(|ty| ty.child("typeType"));
                ty.is_some_and(|ty| is_own(&at.ancestors[..=index], ty))
            });
        }
    }
    false
}

fn methods_named<'a>(body: &'a SyntaxNode, called: &str) -> Vec<&'a SyntaxNode> {
    body.children
        .iter()
        .flat_map(|member| member.children.iter())
        .filter_map(|holder| holder.children.first())
        .map(|declared| {
            declared.child("methodDeclaration").or_else(|| declared.child("interfaceCommonBodyDeclaration")).unwrap_or(declared)
        })
        .filter(|method| matches!(method.kind.as_str(), "methodDeclaration" | "interfaceCommonBodyDeclaration") && name(method) == called)
        .collect()
}

/// Whether the written type, read at a place with these ancestors, is a type of the file that is no
/// future.
fn is_own(ancestors: &[&SyntaxNode], ty: &SyntaxNode) -> bool {
    let Some(root) = ancestors.first().copied() else { return false };
    match written_name(ty).map(|path| named(ancestors, &path)) {
        Some(Named::Declared(declaration)) => never_future(root, declaration, &mut BTreeSet::new()),
        _ => false,
    }
}

/// A written type without annotations and type arguments; an array is no name.
fn written_name(ty: &SyntaxNode) -> Option<String> {
    let mut depth = 0_usize;
    let bare: String = type_text(ty)
        .chars()
        .filter(|c| match c {
            '<' => {
                depth += 1;
                false
            }
            '>' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => depth == 0,
        })
        .collect();
    (!bare.contains('[')).then_some(bare)
}

fn named<'a>(ancestors: &[&'a SyntaxNode], path: &str) -> Named<'a> {
    let first = path.split('.').next().unwrap_or(path);
    if ancestors.iter().any(|a| is_type_parameter_of(a, first)) {
        return Named::Unknown;
    }
    if let Some(local) = local_type(ancestors, first) {
        return if local_only(path) { Named::Declared(local) } else { Named::Unknown };
    }
    match type_named(ancestors, path) {
        Some(declaration) => Named::Declared(declaration),
        None if type_named(ancestors, first).is_some() => Named::Unknown,
        None => Named::Outside(path.to_owned()),
    }
}

/// A member of a local type is not looked up.
fn local_only(path: &str) -> bool {
    !path.contains('.')
}

fn is_type_parameter_of(node: &SyntaxNode, wanted: &str) -> bool {
    node.child("typeParameters").is_some_and(|list| kids(list, "typeParameter").into_iter().any(|p| name(p) == wanted))
}

/// The type that a block around declares, which hides a member or top-level type of its name.
fn local_type<'a>(ancestors: &[&'a SyntaxNode], wanted: &str) -> Option<&'a SyntaxNode> {
    ancestors.iter().rev().filter(|a| BLOCKS.contains(&a.kind.as_str())).find_map(|block| {
        kids(block, "blockStatement")
            .into_iter()
            .filter_map(|statement| statement.child("localTypeDeclaration"))
            .flat_map(|local| local.children.iter())
            .find(|declaration| TYPE_KINDS.contains(&declaration.kind.as_str()) && name(declaration) == wanted)
    })
}

/// Whether the type and every type it extends or implements is shown to be no future.
fn never_future<'a>(root: &'a SyntaxNode, declaration: &'a SyntaxNode, visited: &mut BTreeSet<usize>) -> bool {
    if !visited.insert(declaration.span.start_offset()) {
        return true;
    }
    let place = path_to(root, declaration);
    supertypes(declaration).into_iter().all(|ty| match written_name(ty).map(|path| named(&place, &path)) {
        Some(Named::Declared(supertype)) => never_future(root, supertype, visited),
        Some(Named::Outside(path)) => jdk_never_future(root, &path),
        _ => false,
    })
}

/// The ancestors of `node` below `root`, `node` included.
fn path_to<'a>(root: &'a SyntaxNode, node: &SyntaxNode) -> Vec<&'a SyntaxNode> {
    let mut path = vec![root];
    let mut at = root;
    while !std::ptr::eq(at, node) {
        let around = |child: &&SyntaxNode| {
            child.span.start_offset() <= node.span.start_offset() && child.span.end_offset() >= node.span.end_offset()
        };
        let Some(child) = at.children.iter().find(around) else { break };
        path.push(child);
        at = child;
    }
    path
}

/// The types written after `extends` and `implements`, not those after `permits`.
fn supertypes(declaration: &SyntaxNode) -> Vec<&SyntaxNode> {
    declaration
        .children
        .windows(2)
        .filter(|pair| matches!(pair[0].kind.as_str(), "'extends'" | "'implements'"))
        .flat_map(|pair| if pair[1].kind == "typeList" { kids(&pair[1], "typeType") } else { vec![&pair[1]] })
        .collect()
}

/// Whether a name from outside the file is a type of the JDK that is no future: of `java.lang`, or
/// of `java.*` as imported or qualified. Others, such as those of `javax.swing`, may be one.
fn jdk_never_future(root: &SyntaxNode, path: &str) -> bool {
    let (first, rest) = path.split_once('.').map_or((path, None), |(first, rest)| (first, Some(rest)));
    let imported = imported(root);
    let import = imported.iter().find(|i| i.rsplit('.').next() == Some(first));
    let qualified = match (import, rest) {
        _ if path.starts_with("java.") => path.to_owned(),
        (Some(import), Some(rest)) => format!("{import}.{rest}"),
        (Some(import), None) => import.clone(),
        (None, None) => return JAVA_LANG.contains(&path),
        (None, Some(_)) => return false,
    };
    let simple = qualified.rsplit('.').next().unwrap_or_default();
    qualified.starts_with("java.") && !FUTURES.contains(&simple)
}

/// Whether an unqualified or `this.` `cancel` means a method that a class of the file around the
/// call declares or inherits, and that class is no future.
fn own_cancel(call: &Visit<'_>, on_this: bool) -> bool {
    let Some(root) = call.ancestors.first().copied() else { return false };
    for (at, node) in call.ancestors.iter().enumerate().rev() {
        let found = if TYPE_KINDS.contains(&node.kind.as_str()) {
            declared_class(root, node)
        } else if node.kind == "classCreatorRest" && node.child("classBody").is_some() {
            anonymous_class(root, &call.ancestors[..at], node)
        } else {
            continue;
        };
        match found {
            (false, _) => return false,
            (true, true) => return true,
            (true, false) if on_this => return false,
            (true, false) => {}
        }
    }
    false
}

/// Whether the type is no future, and whether it has a `cancel`.
fn declared_class<'a>(root: &'a SyntaxNode, declaration: &'a SyntaxNode) -> (bool, bool) {
    (never_future(root, declaration, &mut BTreeSet::new()), has_cancel(root, declaration, &mut BTreeSet::new()))
}

/// The same for an anonymous class, whose supertype its creator names.
fn anonymous_class<'a>(root: &'a SyntaxNode, above: &[&'a SyntaxNode], rest: &'a SyntaxNode) -> (bool, bool) {
    let created = above.last().and_then(|creator| creator.child("createdName"));
    let declares = rest.child("classBody").is_some_and(|body| !methods_named(body, CANCEL).is_empty());
    match created.and_then(written_name).map(|path| named(above, &path)) {
        Some(Named::Declared(supertype)) => {
            let (never, inherits) = declared_class(root, supertype);
            (never, declares || inherits)
        }
        Some(Named::Outside(path)) => (jdk_never_future(root, &path), declares),
        _ => (false, declares),
    }
}

/// Whether the type or a type of the file that it extends or implements declares a `cancel`.
fn has_cancel<'a>(root: &'a SyntaxNode, declaration: &'a SyntaxNode, visited: &mut BTreeSet<usize>) -> bool {
    if !visited.insert(declaration.span.start_offset()) {
        return false;
    }
    let declares = declaration
        .children
        .iter()
        .filter(|body| BODIES.contains(&body.kind.as_str()))
        .any(|body| !methods_named(body, CANCEL).is_empty());
    if declares {
        return true;
    }
    let place = path_to(root, declaration);
    supertypes(declaration).into_iter().any(|ty| match written_name(ty).map(|path| named(&place, &path)) {
        Some(Named::Declared(supertype)) => has_cancel(root, supertype, visited),
        _ => false,
    })
}
