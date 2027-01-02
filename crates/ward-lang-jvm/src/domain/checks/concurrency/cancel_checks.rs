//! `cancel(true)` on a future. `CompletableFuture` documents that the flag has no effect on it, so a
//! receiver the file shows to be one interrupts no thread. A `cancel` of a type that the file
//! declares and that is no future is not the one of a future at all.
mod own_types;

use crate::domain::checks::bindings::{Binding, plain_name, reassigned, resolve, unwrapped};
use crate::domain::checks::jnodes::{holder_modifiers, imported, kids, name, resolves};
use crate::domain::checks::style_nodes::{TYPE_KINDS, call_arguments, call_name, call_on};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants, descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const COMPLETABLE: &str = "CompletableFuture";
const QUALIFIED: &str = "java.util.concurrent.CompletableFuture";
const MEMBER: &str = "classBodyDeclaration";
/// The static methods of `CompletableFuture` that return one.
const FACTORIES: [&str; 8] = ["completedFuture", "completedStage", "supplyAsync", "runAsync", "failedFuture", "allOf", "anyOf", "failedStage"];
/// The methods of a `CompletableFuture` that return another.
const STAGES: [&str; 16] = [
    "thenApply", "thenApplyAsync", "thenAccept", "thenAcceptAsync", "thenRun", "thenRunAsync", "thenCompose", "thenComposeAsync",
    "thenCombine", "whenComplete", "handle", "exceptionally", "orTimeout", "completeOnTimeout", "copy", "toCompletableFuture",
];
/// How far a value is followed through locals and calls, which also ends a cycle.
const DEPTH: usize = 6;

/// What one file says about the names of its types.
struct Names {
    /// Whether a bare `CompletableFuture` is the one of the JDK.
    imported: bool,
}

/// A `cancel(true)` on a receiver that may run its task on a thread.
pub fn interrupting_cancel() -> FindBoxed {
    Box::new(|root, _| {
        let names = Names { imported: imports_completable(root) };
        visits(root, &|k| k == "methodCall")
            .into_iter()
            .filter(|call| cancels_interrupting(call.node) && !has_no_thread(&names, call))
            .map(|call| Hit::at(call.node.span))
            .collect()
    })
}

fn imports_completable(root: &SyntaxNode) -> bool {
    let imports: BTreeSet<String> = imported(root);
    let own = visits(root, &|k| TYPE_KINDS.contains(&k)).iter().any(|v| name(v.node) == COMPLETABLE);
    let another = imports.iter().any(|i| i != QUALIFIED && i.ends_with(".CompletableFuture"));
    !own && !another && resolves(&imports, COMPLETABLE, QUALIFIED)
}

fn cancels_interrupting(call: &SyntaxNode) -> bool {
    let arguments = call_arguments(call);
    call_name(call) == "cancel" && matches!(arguments.as_slice(), [only] if text(only) == "true")
}

fn has_no_thread(names: &Names, call: &Visit<'_>) -> bool {
    let receiver = call.parent().and_then(call_on).map(|(receiver, _)| receiver);
    receiver.is_some_and(|receiver| completable(names, call, receiver, DEPTH) || from_factory(call, receiver)) || own_types::no_future(call)
}

fn takes_a_task(call: &SyntaxNode) -> bool {
    call_arguments(call).iter().any(|argument| argument.children.iter().any(|c| c.kind == "lambdaExpression" || c.kind == "'::'"))
}

/// How the name of a factory of a future that is already done starts, such as `immediateFuture`.
const ALREADY_DONE: [&str; 6] = ["immediate", "completed", "failed", "constant", "successful", "cancelled"];

/// Whether the future is what a static factory of another type returns, straight or through a local
/// that keeps it, and the factory says that it is already done: it has no task to interrupt. Any
/// other factory, also one of the project, may have started one.
fn from_factory(at: &Visit<'_>, expression: &SyntaxNode) -> bool {
    let expression = unwrapped(expression);
    if let Some(written) = plain_name(expression) {
        return match resolve(at, &written) {
            Some(Binding::Local { value: Some(value), scope }) if !reassigned(scope, &written) => factory_call(at, value),
            _ => false,
        };
    }
    factory_call(at, expression)
}

fn factory_call(at: &Visit<'_>, expression: &SyntaxNode) -> bool {
    let [receiver, dot, call] = unwrapped(expression).children.as_slice() else { return false };
    if dot.kind != "'.'" || call.kind != "methodCall" || !ALREADY_DONE.iter().any(|start| call_name(call).starts_with(start)) || takes_a_task(call) {
        return false;
    }
    let written = text(receiver);
    let simple = written.rsplit('.').next().unwrap_or_default();
    let type_name = simple.starts_with(|c: char| c.is_ascii_uppercase()) && simple.contains(|c: char| c.is_ascii_lowercase());
    type_name && !written.contains('(') && resolve(at, &written).is_none()
}

fn is_completable_name(names: &Names, written: &str) -> bool {
    let bare = written.split('<').next().unwrap_or_default();
    bare == QUALIFIED || (bare == COMPLETABLE && names.imported)
}

/// Whether the expression, read at the place of `at`, is a `CompletableFuture`.
fn completable(names: &Names, at: &Visit<'_>, expression: &SyntaxNode, depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else { return false };
    let expression = unwrapped(expression);
    if let Some(written) = plain_name(expression) {
        return named_value(names, at, &written, depth);
    }
    match expression.children.as_slice() {
        [new, creator] if new.kind == "'new'" => creates_completable(names, creator),
        [only] if only.kind == "methodCall" => own_method(names, at, &call_name(only), depth),
        [receiver, dot, selected] if dot.kind == "'.'" => selected_value(names, at, receiver, selected, depth),
        _ => false,
    }
}

/// `new CompletableFuture<>()`, not an anonymous subclass, which may override `cancel`.
fn creates_completable(names: &Names, creator: &SyntaxNode) -> bool {
    let class_body = creator.child("classCreatorRest").and_then(|rest| rest.child("classBody"));
    class_body.is_none() && creator.child("createdName").is_some_and(|created| is_completable_name(names, &text(created)))
}

fn selected_value(names: &Names, at: &Visit<'_>, receiver: &SyntaxNode, selected: &SyntaxNode, depth: usize) -> bool {
    let on_this = text(receiver) == "this";
    if selected.kind == "identifier" {
        return on_this && field_value(names, at, &text(selected), depth);
    }
    if selected.kind != "methodCall" {
        return false;
    }
    let called = call_name(selected);
    if on_this {
        own_method(names, at, &called, depth)
    } else if is_completable_name(names, &text(receiver)) {
        FACTORIES.contains(&called.as_str())
    } else {
        STAGES.contains(&called.as_str()) && completable(names, at, receiver, depth)
    }
}

fn named_value(names: &Names, at: &Visit<'_>, written: &str, depth: usize) -> bool {
    match resolve(at, written) {
        Some(Binding::Local { value, scope }) => {
            declared_completable(names, scope, written, at)
                || value.is_some_and(|value| !reassigned(scope, written) && completable(names, at, value, depth))
        }
        Some(Binding::Parameter) => parameter_completable(names, at, written),
        Some(Binding::Field) => field_value(names, at, written, depth),
        None => false,
    }
}

/// The declaration of the local `written` of `scope` that stands last before `at`.
fn local_declaration<'a>(scope: &'a SyntaxNode, written: &str, at: &Visit<'_>) -> Option<&'a SyntaxNode> {
    all_descendants(scope)
        .into_iter()
        .filter(|n| matches!(n.kind.as_str(), "localVariableDeclaration" | "resource"))
        .rfind(|n| n.span.start_offset() < at.node.span.start_offset() && declares(n, written))
}

/// Whether the local `written` of `scope`, declared last before `at`, has the type written.
fn declared_completable(names: &Names, scope: &SyntaxNode, written: &str, at: &Visit<'_>) -> bool {
    local_declaration(scope, written, at).is_some_and(|declaration| typed(names, declaration))
}

fn declares(declaration: &SyntaxNode, written: &str) -> bool {
    descendants(declaration, "variableDeclaratorId").into_iter().any(|id| name(id) == written)
}

fn typed(names: &Names, declaration: &SyntaxNode) -> bool {
    let ty = declaration.child("typeType").or_else(|| declaration.child("typeTypeOrVoid"));
    ty.is_some_and(|ty| is_completable_name(names, &text(ty)))
}

/// The nearest parameter `written`, with where the node that declares it stands among the ancestors.
fn parameter_declaration<'a>(at: &Visit<'a>, written: &str) -> Option<(usize, &'a SyntaxNode)> {
    at.ancestors.iter().enumerate().rev().find_map(|(index, a)| {
        ["formalParameters", "lambdaParameters"]
            .iter()
            .filter_map(|kind| a.child(kind))
            .flat_map(|list| descendants(list, "formalParameter"))
            .find(|parameter| declares(parameter, written))
            .map(|parameter| (index, parameter))
    })
}

/// Whether the nearest parameter `written` is declared a `CompletableFuture`.
fn parameter_completable(names: &Names, at: &Visit<'_>, written: &str) -> bool {
    parameter_declaration(at, written).is_some_and(|(_, parameter)| typed(names, parameter))
}

/// The nearest field `written`: where its class body stands among the ancestors, the member that
/// declares it and the declaration.
fn field_declaration<'a>(at: &Visit<'a>, written: &str) -> Option<(usize, &'a SyntaxNode, &'a SyntaxNode)> {
    let bodies = at.ancestors.iter().enumerate().rev().filter(|(_, a)| a.kind == "classBody" || a.kind == "enumBodyDeclarations");
    bodies.into_iter().find_map(|(index, body)| {
        kids(body, MEMBER).into_iter().find_map(|member| {
            let field = member.child("memberDeclaration").and_then(|m| m.child("fieldDeclaration"))?;
            declares(field, written).then_some((index, member, field))
        })
    })
}

/// Whether the nearest field `written` is declared a `CompletableFuture`, or is final and starts
/// from one.
fn field_value(names: &Names, at: &Visit<'_>, written: &str, depth: usize) -> bool {
    let Some((_, member, field)) = field_declaration(at, written) else { return false };
    typed(names, field) || (is_final(member) && initial_values(field, written).any(|value| completable(names, at, value, depth)))
}

fn is_final(member: &SyntaxNode) -> bool {
    holder_modifiers(member).iter().any(|m| m == "final")
}

/// The values the declarators of `written` in a field declaration start from.
fn initial_values<'a, 'b>(field: &'a SyntaxNode, written: &'b str) -> impl Iterator<Item = &'a SyntaxNode> + use<'a, 'b> {
    descendants(field, "variableDeclarator")
        .into_iter()
        .filter(move |declarator| declares(declarator, written))
        .filter_map(|declarator| declarator.child("variableInitializer").and_then(|v| v.child("expression")))
}

/// Whether every method `called` of the classes around `at` returns a `CompletableFuture`: by its
/// return type, or, when no subclass can replace it, by every value it returns.
fn own_method(names: &Names, at: &Visit<'_>, called: &str, depth: usize) -> bool {
    let bodies = at.ancestors.iter().enumerate().rev().filter(|(_, a)| a.kind == "classBody" || a.kind == "enumBodyDeclarations");
    for (index, body) in bodies {
        let methods: Vec<(&SyntaxNode, &SyntaxNode)> = kids(body, MEMBER).into_iter().filter_map(|m| method_named(m, called)).collect();
        if !methods.is_empty() {
            return methods.iter().all(|(member, method)| returns_completable(names, &at.ancestors[..=index], member, method, depth));
        }
    }
    false
}

fn method_named<'a>(member: &'a SyntaxNode, called: &str) -> Option<(&'a SyntaxNode, &'a SyntaxNode)> {
    let declared = member.child("memberDeclaration")?.children.first()?;
    let method = declared.child("methodDeclaration").unwrap_or(declared);
    (method.kind == "methodDeclaration" && name(method) == called).then_some((member, method))
}

fn returns_completable(names: &Names, path: &[&SyntaxNode], member: &SyntaxNode, method: &SyntaxNode, depth: usize) -> bool {
    let fixed = holder_modifiers(member).iter().any(|m| matches!(m.as_str(), "private" | "static" | "final"));
    typed(names, method) || (fixed && returns_values(names, path, method, depth))
}

fn returns_values(names: &Names, path: &[&SyntaxNode], method: &SyntaxNode, depth: usize) -> bool {
    let returns: Vec<Visit<'_>> = visits(method, &|k| k == "statement")
        .into_iter()
        .filter(|v| v.node.children.first().is_some_and(|c| c.kind == "'return'"))
        .filter(|v| !v.ancestors.iter().any(|a| a.kind == "lambdaExpression" || a.kind == "classCreatorRest"))
        .collect();
    !returns.is_empty()
        && returns.into_iter().all(|mut statement| {
            let mut ancestors = path.to_vec();
            ancestors.extend(&statement.ancestors);
            statement.ancestors = ancestors;
            statement.node.child("expression").is_some_and(|value| completable(names, &statement, value, depth))
        })
}
