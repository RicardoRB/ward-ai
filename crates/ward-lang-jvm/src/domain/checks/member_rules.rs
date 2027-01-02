//! Java checks that read the members of one class: what a class declares against what it says it
//! is, which fields a constructor or a lock touches, and annotations that do not fit a member.
use crate::domain::tree_shapes::{BINARY_PARTS, MEMBER_ACCESS_PARTS};
use ward_analysis_engine::domain::regex::Builtin;
use super::jnodes::{
    field_names, holder_modifiers, imported, kid, kids, members_of, modifiers, name,
    parameter_types, simple_name,
};
use super::members;
use super::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaves, text, visits};

/// The children of `synchronized (lock) { ... }` at least: the keyword, the lock and the block.
const SYNCHRONIZED_PARTS: usize = 4;

const TYPE_KINDS: [&str; 5] = [
    "classDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "interfaceDeclaration",
    "annotationTypeDeclaration",
];
/// Nodes that open a new class body, where `super` and the fields mean something else.
const BODIES: [&str; 7] = [
    "classDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "interfaceDeclaration",
    "annotationTypeDeclaration",
    "classCreatorRest",
    "enumConstant",
];

fn regex(source: &str) -> Builtin {
    Builtin::new(source)
}

fn identifier_span(node: &SyntaxNode) -> ward_analysis_api::domain::ir::Span {
    kid(node, "identifier").unwrap_or(node).span
}

fn classes(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|k| k == "classDeclaration")
        .into_iter()
        .map(|v| v.node)
        .collect()
}

/// Whether the file declares a type called `simple`, or imports another one of that name than
/// `qualified`: a call on that name then does not name the library class.
fn shadowed(root: &SyntaxNode, simple: &str, qualified: &str) -> bool {
    let declared = visits(root, &|k| TYPE_KINDS.contains(&k))
        .into_iter()
        .any(|v| name(v.node) == simple);
    let suffix = format!(".{simple}");
    declared
        || imported(root)
            .iter()
            .any(|i| i.ends_with(&suffix) && i != qualified)
}

fn imports_any(root: &SyntaxNode, names: &[&str]) -> bool {
    let imports = imported(root);
    names.iter().any(|n| imports.contains(*n))
}

// ---- a class that says less than it is ----

fn implements_comparable(class: &SyntaxNode) -> bool {
    let mut after_implements = false;
    for child in &class.children {
        if child.kind == "'implements'" {
            after_implements = true;
        } else if after_implements && child.kind == "typeList" {
            return kids(child, "typeType").into_iter().any(|t| {
                let written = text(t);
                written == "Comparable"
                    || written.starts_with("Comparable<")
                    || written.starts_with("java.lang.Comparable")
            });
        }
    }
    false
}

/// Whether the only parameter of `method` is of `class`, or of `Object`: only then would declaring
/// `Comparable` make the method the one that sorting calls.
fn takes_its_own_class(method: &SyntaxNode, class: &SyntaxNode) -> bool {
    let own = name(class);
    matches!(parameter_types(method).as_slice(), [only] if {
        let written = only.split('<').next().unwrap_or_default();
        written == own || written == "Object"
    })
}

/// A `compareTo(T)` returning `int` in a class that does not implement `Comparable` and has no
/// superclass that could.
pub fn missing_implements_comparable() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in classes(root) {
            if kid(class, "'extends'").is_some() || implements_comparable(class) {
                continue;
            }
            for member in members_of(class) {
                let method = member.node;
                let compares = method.kind == members::METHOD
                    && name(method) == "compareTo"
                    && takes_its_own_class(method, class)
                    && kid(method, "typeTypeOrVoid").is_some_and(|t| text(t) == "int")
                    && !holder_modifiers(member.holder).iter().any(|m| m == "static" || m == "private");
                if compares {
                    hits.push(Hit::at(identifier_span(method)));
                }
            }
        }
        hits
    })
}

fn super_calls<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if BODIES.contains(&child.kind.as_str()) {
            continue;
        }
        if child.kind == "expression"
            && child.children.len() == BINARY_PARTS
            && text(&child.children[0]) == "super"
            && child.children[1].kind == "'.'"
            && child.children[2].kind == "methodCall"
        {
            out.push(&child.children[2]);
        }
        super_calls(child, out);
    }
}

/// A call of `super.equals` or `super.hashCode` in a class that extends nothing, so it reaches
/// `Object` and compares identity.
pub fn super_call_to_object_method() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in classes(root) {
            if kid(class, "'extends'").is_some() {
                continue;
            }
            let mut calls = Vec::new();
            if let Some(body) = kid(class, members::CLASS_BODY) {
                super_calls(body, &mut calls);
            }
            hits.extend(
                calls
                    .into_iter()
                    .filter(|call| matches!(name(call).as_str(), "equals" | "hashCode"))
                    .map(|call| Hit::with(call.span, name(call))),
            );
        }
        hits
    })
}

const SUBCLASS_OF_THROWABLE: &str = "^(?:[\\w.]*\\.)?\\w*(?:Exception|Error|Throwable)$";

/// An `equals` or `hashCode` in a class that extends an exception or error, by the name written.
pub fn throwable_equals_hash_code() -> FindBoxed {
    let throwable = regex(SUBCLASS_OF_THROWABLE);
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for class in classes(root) {
            let Some(parent) = kid(class, "typeType") else {
                continue;
            };
            if kid(class, "'extends'").is_none() || !throwable.is_match(&text(parent)) {
                continue;
            }
            for member in members_of(class) {
                let method = member.node;
                let types = parameter_types(method);
                let declares = method.kind == members::METHOD
                    && match name(method).as_str() {
                        "equals" => types.len() == 1 && types[0].ends_with("Object"),
                        "hashCode" => types.is_empty(),
                        _ => false,
                    };
                if declares {
                    hits.push(Hit::with(identifier_span(method), name(method)));
                }
            }
        }
        hits
    })
}

// ---- nested classes ----

/// A private nested type whose name appears nowhere outside its own declaration.
pub fn unused_nested_class() -> FindBoxed {
    Box::new(|root, _| {
        let names: Vec<(usize, String)> = leaves(root)
            .into_iter()
            .filter(|leaf| leaf.kind == "IDENTIFIER")
            .map(|leaf| (leaf.span.start_offset(), text(leaf)))
            .collect();
        let mut hits = Vec::new();
        for visit in visits(root, &|k| TYPE_KINDS.contains(&k)) {
            let nested = visit
                .ancestors
                .iter()
                .any(|a| TYPE_KINDS.contains(&a.kind.as_str()));
            let written = modifiers(&visit);
            let plain_private = written.iter().any(|m| m == "private")
                && !written.iter().any(|m| m.starts_with('@'));
            let own = name(visit.node);
            let (start, end) = (visit.node.span.start_offset(), visit.node.span.end_offset());
            let used = names
                .iter()
                .any(|(at, word)| *word == own && (*at < start || *at >= end));
            if nested && plain_private && !own.is_empty() && !used {
                hits.push(Hit::with(identifier_span(visit.node), own));
            }
        }
        hits
    })
}

// ---- time read when a class loads ----

const TIME_TYPES: [&str; 9] = [
    "Instant",
    "LocalDate",
    "LocalDateTime",
    "LocalTime",
    "OffsetDateTime",
    "OffsetTime",
    "ZonedDateTime",
    "Year",
    "YearMonth",
];

fn time_calls<'a>(node: &'a SyntaxNode, root: &SyntaxNode, out: &mut Vec<(&'a SyntaxNode, String)>) {
    for child in &node.children {
        if child.kind == "lambdaExpression" || child.kind == "classCreatorRest" {
            continue;
        }
        if child.kind == "expression"
            && child.children.len() == MEMBER_ACCESS_PARTS
            && child.children[1].kind == "'.'"
            && child.children[2].kind == "methodCall"
        {
            let receiver = text(&child.children[0]);
            let method = name(&child.children[2]);
            let current = receiver == "System"
                && matches!(method.as_str(), "currentTimeMillis" | "nanoTime")
                && !shadowed(root, "System", "java.lang.System");
            let simple = receiver.strip_prefix("java.time.").unwrap_or(&receiver);
            let clock = method == "now"
                && TIME_TYPES.contains(&simple)
                && !shadowed(root, simple, &format!("java.time.{simple}"));
            if current || clock {
                out.push((child, format!("{receiver}.{method}()")));
            }
        }
        time_calls(child, root, out);
    }
}

/// A static field whose initializer reads the clock, so the time is fixed when the class loads.
pub fn time_in_static_initializer() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == members::FIELD) {
            if !modifiers(&visit).iter().any(|m| m == "static") {
                continue;
            }
            let mut found = Vec::new();
            for initializer in all_descendants(visit.node)
                .into_iter()
                .filter(|n| n.kind == "variableInitializer")
            {
                time_calls(initializer, root, &mut found);
            }
            hits.extend(found.into_iter().map(|(call, value)| Hit::with(call.span, value)));
        }
        hits
    })
}

// ---- static fields written by an instance ----

const ASSIGNMENTS: [&str; 11] = [
    "'='", "'+='", "'-='", "'*='", "'/='", "'%='", "'&='", "'|='", "'^='", "'<<='", "'>>='",
];

fn declared_names(node: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(node)
        .into_iter()
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .collect()
}

fn fields_where(class: &SyntaxNode, wanted: fn(&[String]) -> bool) -> BTreeSet<String> {
    members_of(class)
        .into_iter()
        .filter(|m| m.node.kind == members::FIELD)
        .filter(|m| wanted(&holder_modifiers(m.holder)))
        .flat_map(|m| field_names(m.node))
        .collect()
}

fn is_static_not_final(written: &[String]) -> bool {
    written.iter().any(|m| m == "static") && !written.iter().any(|m| m == "final")
}

/// The expressions that write to a variable, with the text of what they write to.
fn writes<'a>(node: &'a SyntaxNode, out: &mut Vec<(&'a SyntaxNode, String)>) {
    for child in &node.children {
        if child.kind == "classCreatorRest" || child.kind == "lambdaExpression" {
            continue;
        }
        if child.kind == "expression" {
            match child.children.as_slice() {
                [target, op, _] if ASSIGNMENTS.contains(&op.kind.as_str()) => {
                    out.push((child, text(target)));
                }
                [target, op] | [op, target] if matches!(op.kind.as_str(), "'++'" | "'--'") => {
                    out.push((child, text(target)));
                }
                _ => {}
            }
        }
        writes(child, out);
    }
}

/// A constructor that assigns a static field of its class, so each new object changes shared state.
pub fn static_assignment_in_constructor() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for class in classes(root) {
            let statics = fields_where(class, is_static_not_final);
            if statics.is_empty() {
                continue;
            }
            let class_name = name(class);
            for member in members_of(class) {
                if member.node.kind != members::CONSTRUCTOR {
                    continue;
                }
                let locals = declared_names(member.node);
                let mut found = Vec::new();
                writes(member.node, &mut found);
                for (assignment, target) in found {
                    let own = format!("{class_name}.");
                    let (written, qualified) = match target.strip_prefix(&own).or_else(|| target.strip_prefix("this.")) {
                        Some(rest) => (rest, true),
                        None => (target.as_str(), false),
                    };
                    if statics.contains(written) && (qualified || !locals.contains(written)) {
                        hits.push(Hit::with(assignment.span, written));
                    }
                }
            }
        }
        hits
    })
}

// ---- locks ----

fn locking_type<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    ancestors
        .iter()
        .rev()
        .find(|a| BODIES.contains(&a.kind.as_str()))
        .copied()
        .filter(|a| a.kind == "classDeclaration")
}

fn enclosing_code<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    ancestors
        .iter()
        .rev()
        .find(|a| a.kind == members::METHOD || a.kind == members::CONSTRUCTOR)
        .copied()
}

/// A `synchronized` block on a field of its class that is not `final`: the lock object can change
/// under the threads that hold it.
pub fn synchronize_on_non_final_field() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "statement") {
            let parts = &visit.node.children;
            if parts.len() < SYNCHRONIZED_PARTS || parts[0].kind != "'synchronized'" {
                continue;
            }
            let Some(class) = locking_type(&visit.ancestors) else {
                continue;
            };
            let lock = text(&parts[2]);
            let (field, explicit) = match lock.strip_prefix("this.") {
                Some(rest) => (rest.to_owned(), true),
                None => (lock.clone(), false),
            };
            let fields = fields_where(class, |written| !written.iter().any(|m| m == "final"));
            let locals = enclosing_code(&visit.ancestors).map(declared_names).unwrap_or_default();
            if fields.contains(&field) && (explicit || !locals.contains(&field)) {
                hits.push(Hit::with(parts[2].span, field));
            }
        }
        hits
    })
}

// ---- catching what must be kept ----

/// A catch of `InterruptedException` that neither throws nor sets the interrupt flag again.
pub fn interrupted_exception_swallowed() -> FindBoxed {
    Box::new(|root, _| {
        if shadowed(root, "InterruptedException", "java.lang.InterruptedException") {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == "catchClause") {
            let Some(types) = kid(visit.node, "catchType") else {
                continue;
            };
            let catches = kids(types, "qualifiedName")
                .into_iter()
                .any(|t| matches!(text(t).as_str(), "InterruptedException" | "java.lang.InterruptedException"));
            let Some(block) = kid(visit.node, "block") else {
                continue;
            };
            let inside = all_descendants(block);
            let rethrows = inside
                .iter()
                .any(|n| n.kind == "statement" && n.children.first().is_some_and(|c| c.kind == "'throw'"));
            let restores = inside.iter().any(|n| n.kind == "methodCall" && name(n) == "interrupt");
            if catches && !rethrows && !restores {
                hits.push(Hit::at(types.span));
            }
        }
        hits
    })
}

/// A `System.console()` compared with `null`: since JDK 22 a console can exist without a terminal.
pub fn system_console_null() -> FindBoxed {
    Box::new(|root, _| {
        if shadowed(root, "System", "java.lang.System") {
            return Vec::new();
        }
        visits(root, &|k| k == "expression")
            .into_iter()
            .map(|v| v.node)
            .filter(|n| n.children.len() == BINARY_PARTS && matches!(n.children[1].kind.as_str(), "'=='" | "'!='"))
            .filter(|n| {
                let (left, right) = (text(&n.children[0]), text(&n.children[2]));
                (left == "System.console()" && right == "null")
                    || (left == "null" && right == "System.console()")
            })
            .map(|n| Hit::at(n.span))
            .collect()
    })
}

// ---- modifiers and annotations that do not fit ----

/// A field that is both `static` and `transient`: serialization never reads a static field.
pub fn transient_misuse() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == members::FIELD)
            .into_iter()
            .filter(|v| {
                let written = modifiers(v);
                written.iter().any(|m| m == "static") && written.iter().any(|m| m == "transient")
            })
            .flat_map(|v| {
                all_descendants(v.node)
                    .into_iter()
                    .filter(|n| n.kind == "variableDeclaratorId")
                    .map(|n| Hit::with(n.span, text(n)))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

/// A static member guarded by `this`: the lock belongs to an instance, the member to the class.
pub fn static_guarded_by_instance() -> FindBoxed {
    let guarded = regex("^@(?:[\\w.]*\\.)?GuardedBy\\((?:value=)?\"this\"\\)$");
    Box::new(move |root, _| {
        visits(root, &|k| k == members::FIELD || k == members::METHOD)
            .into_iter()
            .filter(|v| {
                let written = modifiers(v);
                written.iter().any(|m| m == "static") && written.iter().any(|m| guarded.is_match(m))
            })
            .map(|v| {
                let at = kid(v.node, "identifier")
                    .or_else(|| all_descendants(v.node).into_iter().find(|n| n.kind == "variableDeclaratorId"))
                    .unwrap_or(v.node);
                Hit::at(at.span)
            })
            .collect()
    })
}

const INJECT_IMPORTS: [&str; 4] = [
    "javax.inject.Inject",
    "jakarta.inject.Inject",
    "javax.inject.*",
    "jakarta.inject.*",
];

/// A `final` field annotated `@Inject` (`javax` or `jakarta`), which the container cannot set.
pub fn javax_inject_on_final_field() -> FindBoxed {
    Box::new(|root, _| {
        let imported_inject = imports_any(root, &INJECT_IMPORTS);
        visits(root, &|k| k == members::FIELD)
            .into_iter()
            .filter(|v| {
                let written = modifiers(v);
                let injected = written.iter().any(|m| {
                    (imported_inject && m == "@Inject")
                        || m.starts_with("@javax.inject.Inject")
                        || m.starts_with("@jakarta.inject.Inject")
                });
                injected && written.iter().any(|m| m == "final")
            })
            .flat_map(|v| {
                all_descendants(v.node)
                    .into_iter()
                    .filter(|n| n.kind == "variableDeclaratorId")
                    .map(|n| Hit::with(n.span, text(n)))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

fn annotated(holder: &SyntaxNode, annotation: &str) -> bool {
    holder_modifiers(holder).iter().any(|m| {
        let written = m.strip_prefix('@').unwrap_or("");
        simple_name(written.split('(').next().unwrap_or(written)) == annotation
    })
}

/// A class with a constructor marked `@Inject` and another marked `@AssistedInject`.
pub fn assisted_inject_and_inject() -> FindBoxed {
    Box::new(|root, _| {
        let assisted = imported(root).iter().any(|i| i.ends_with(".AssistedInject") || i.ends_with(".assistedinject.*"));
        if !assisted {
            return Vec::new();
        }
        classes(root)
            .into_iter()
            .filter(|class| {
                let constructors: Vec<_> = members_of(class)
                    .into_iter()
                    .filter(|m| m.node.kind == members::CONSTRUCTOR)
                    .collect();
                constructors.iter().any(|m| annotated(m.holder, "Inject"))
                    && constructors.iter().any(|m| annotated(m.holder, "AssistedInject"))
            })
            .map(|class| Hit::at(identifier_span(class)))
            .collect()
    })
}

/// A `@Provides` method that only returns its one parameter: `@Binds` says the same without code.
pub fn use_binds() -> FindBoxed {
    Box::new(|root, _| {
        if !imports_any(root, &["dagger.Provides", "dagger.*"]) {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for class in all_classes_like(root) {
            for member in members_of(class) {
                let method = member.node;
                if method.kind != members::METHOD || !annotated(member.holder, "Provides") {
                    continue;
                }
                let params: Vec<String> = all_descendants(method)
                    .into_iter()
                    .filter(|n| n.kind == "formalParameter")
                    .filter_map(|p| kid(p, "variableDeclaratorId").map(text))
                    .collect();
                let statements: Vec<&SyntaxNode> = kid(method, "methodBody")
                    .and_then(|b| kid(b, "block"))
                    .map(|b| kids(b, "blockStatement"))
                    .unwrap_or_default();
                let returns_parameter = params.len() == 1
                    && statements.len() == 1
                    && text(statements[0]) == format!("return{};", params[0]);
                if returns_parameter {
                    hits.push(Hit::at(identifier_span(method)));
                }
            }
        }
        hits
    })
}

fn all_classes_like(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|k| k == "classDeclaration" || k == "interfaceDeclaration")
        .into_iter()
        .map(|v| v.node)
        .collect()
}

const MODULE_BASES: [&str; 4] = [
    "AbstractModule",
    "PrivateModule",
    "com.google.inject.AbstractModule",
    "com.google.inject.PrivateModule",
];

/// An instance field of a Guice module that is not `final`: a module is configuration, not state.
pub fn mutable_guice_module() -> FindBoxed {
    Box::new(|root, _| {
        if !imports_any(
            root,
            &["com.google.inject.AbstractModule", "com.google.inject.PrivateModule", "com.google.inject.*"],
        ) {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for class in classes(root) {
            let module = kid(class, "'extends'").is_some()
                && kid(class, "typeType").is_some_and(|t| MODULE_BASES.contains(&text(t).as_str()));
            if !module {
                continue;
            }
            for member in members_of(class) {
                let written = holder_modifiers(member.holder);
                let mutable = member.node.kind == members::FIELD
                    && !written.iter().any(|m| m == "final" || m == "static");
                if mutable {
                    hits.extend(field_names(member.node).into_iter().map(|n| Hit::with(member.node.span, n)));
                }
            }
        }
        hits
    })
}

// ---- names ----

/// Whether `method` says it overrides, so its name is chosen elsewhere.
fn is_override(method: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    method.kind == members::METHOD
        && ancestors.iter().rev().take(2).any(|holder| holder_modifiers(holder).iter().any(|m| m == "@Override"))
}

/// A boolean named for what it is not, such as `isNotReady`: a negation of it reads twice.
pub fn negative_boolean() -> FindBoxed {
    let negative = regex("^(?:is)?[nN]ot[A-Z]\\w*$");
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| {
            matches!(k, "fieldDeclaration" | "localVariableDeclaration" | "formalParameter" | "methodDeclaration")
        }) {
            let node = visit.node;
            let written = kid(node, "typeType").or_else(|| kid(node, "typeTypeOrVoid")).map(text);
            if !matches!(written.as_deref(), Some("boolean" | "Boolean")) || is_override(node, &visit.ancestors) {
                continue;
            }
            let mut named: Vec<&SyntaxNode> = Vec::new();
            if node.kind == members::METHOD {
                named.extend(kid(node, "identifier"));
            } else if node.kind == "formalParameter" {
                named.extend(kid(node, "variableDeclaratorId"));
            } else {
                named.extend(all_descendants(node).into_iter().filter(|n| n.kind == "variableDeclaratorId"));
            }
            hits.extend(
                named
                    .into_iter()
                    .filter(|n| negative.is_match(&text(n)))
                    .map(|n| Hit::with(n.span, text(n))),
            );
        }
        hits
    })
}
