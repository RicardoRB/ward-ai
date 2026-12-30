//! The nullness rules that read the syntax of a file without the declarations model: where a
//! nullable annotation sits, what a method does with a parameter, and which fields a constructor
//! leaves unset.
use super::syntax::{self, first, simple_name};
use super::tokens::{self, Use};
use crate::domain::checks::closed_type::cannot_be_subclassed;
use crate::domain::checks::jnodes::{field_names, holder_modifiers};
use crate::domain::checks::members;
use crate::domain::checks::shadowing::redefines;
use crate::domain::checks::support::{Hit, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const TYPE_USE_IMPORTS: [&str; 2] = [
    "org.jspecify.annotations.Nullable;",
    "org.checkerframework.checker.nullness.qual.Nullable;",
];
const NON_NULL: [&str; 3] = ["Nonnull", "NonNull", "NotNull"];
const MODIFIER_KINDS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "annotation"];

fn hit(node: &SyntaxNode, value: impl Into<String>) -> Hit {
    Hit::with(node.span, value)
}

// ---- nullable-on-containing-class

/// A type-use `@Nullable` written before a nested type name such as `@Nullable Outer.Inner`: it
/// annotates `Outer`, not `Inner`. The annotation counts as type-use only when the file imports
/// one that is, from JSpecify or the Checker Framework.
pub fn nullable_on_containing_class(root: &SyntaxNode) -> Vec<Hit> {
    let type_use = visits(root, &|kind| kind == "importDeclaration")
        .iter()
        .map(|visit| text(visit.node))
        .any(|written| {
            written
                .strip_prefix("import")
                .is_some_and(|rest| TYPE_USE_IMPORTS.contains(&rest))
        });
    if !type_use {
        return Vec::new();
    }
    visits(root, &|kind| kind == "typeType")
        .iter()
        .filter(|visit| is_nullable_nested(visit))
        .map(|visit| hit(visit.node, ""))
        .collect()
}

fn is_nullable_nested(visit: &Visit<'_>) -> bool {
    annotation_texts(visit).iter().any(|note| note == "@Nullable")
        && visit
            .node
            .children
            .iter()
            .filter(|child| child.kind == "classOrInterfaceType")
            .any(|child| nested(&text(child)))
}

/// Whether the text starts with an upper-case name, maybe with type arguments, then a dot and an
/// upper-case letter.
fn nested(written: &str) -> bool {
    let bytes = written.as_bytes();
    if !bytes.first().is_some_and(u8::is_ascii_uppercase) {
        return false;
    }
    let mut at = 1;
    while bytes
        .get(at)
        .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
    {
        at += 1;
    }
    if bytes.get(at) == Some(&b'<') {
        match written[at..].find('>') {
            Some(close) => at += close + 1,
            None => return false,
        }
    }
    bytes.get(at) == Some(&b'.') && bytes.get(at + 1).is_some_and(u8::is_ascii_uppercase)
}

/// The annotations written before the type: on it, or on the declaration it types.
fn annotation_texts(visit: &Visit<'_>) -> Vec<String> {
    let mut texts: Vec<String> = visit
        .node
        .children
        .iter()
        .filter(|child| child.kind == "annotation")
        .map(text)
        .collect();
    let Some(parent) = visit.parent() else {
        return texts;
    };
    if parent.kind == "formalParameter" || parent.kind == "localVariableDeclaration" {
        texts.extend(
            parent
                .children
                .iter()
                .filter(|child| child.kind == "variableModifier")
                .map(text),
        );
    } else if parent.kind == "fieldDeclaration" || parent.kind == "methodDeclaration" {
        let member = visit
            .ancestors
            .iter()
            .rev()
            .find(|node| node.kind == "classBodyDeclaration");
        if let Some(holder) = member {
            texts.extend(
                holder
                    .children
                    .iter()
                    .filter(|child| MODIFIER_KINDS.contains(&child.kind.as_str()))
                    .map(text),
            );
        }
    }
    texts
}

// ---- nullable-parameter-dereferenced

/// A parameter annotated `@Nullable` that its method only ever uses as the receiver of a member
/// access, so the method needs it to be non-null.
pub fn nullable_parameter_dereferenced(root: &SyntaxNode) -> Vec<Hit> {
    let mut hits = Vec::new();
    for method in visits(root, &|kind| kind == "methodDeclaration") {
        let bodies: Vec<&SyntaxNode> = method
            .node
            .children
            .iter()
            .filter(|child| child.kind == "methodBody")
            .collect();
        for parameter in all_descendants(method.node) {
            if parameter.kind == "formalParameter" && nullable_parameter(parameter) {
                report_parameter(parameter, &bodies, &mut hits);
            }
        }
    }
    hits
}

fn report_parameter(parameter: &SyntaxNode, bodies: &[&SyntaxNode], hits: &mut Vec<Hit>) {
    let names = field_names(parameter);
    if names.len() != 1 || bodies.is_empty() {
        return;
    }
    let name = &names[0];
    let all = tokens::tokens(bodies);
    let uses = tokens::uses(&all, name);
    if !uses.is_empty()
        && uses.iter().all(|used| used.usage == Use::Receiver)
        && !tokens::assigns(&all, name)
    {
        hits.push(hit(parameter, name.clone()));
    }
}

/// Whether a `Nullable` annotation applies to the parameter itself: one on the parameter or in
/// front of its type when the type is no array, one on the outermost array brackets, or one on the
/// varargs ellipsis.
fn nullable_parameter(parameter: &SyntaxNode) -> bool {
    let ty = first(parameter, "typeType");
    let mut notes = syntax::annotations(parameter);
    match ty {
        Some(node) if syntax::is_array(node) => {
            notes.clear();
            notes.extend(outer_brackets(node));
        }
        Some(node) => notes.extend(syntax::annotations(node)),
        None => {}
    }
    notes.extend(parameter.children.iter().filter(|c| c.kind == "annotation"));
    notes.iter().any(|note| simple_name(note) == "Nullable")
}

/// The annotations between the element type and the first array bracket of `ty`.
fn outer_brackets(ty: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    let mut element = false;
    for child in &ty.children {
        if text(child) == "[" {
            break;
        }
        if element && child.kind == "annotation" {
            out.push(child);
        }
        element |= child.kind == "classOrInterfaceType" || child.kind == "primitiveType";
    }
    out
}

// ---- null-return-dereference

/// A dereference of the result of a method of the same class that can return `null`: a call
/// followed by a member access, or a local variable assigned from the call whose uses are all
/// member accesses. A method counts when every overload returns a literal `null` somewhere and
/// none is annotated non-null.
pub fn null_return_dereference(root: &SyntaxNode) -> Vec<Hit> {
    let mut hits = Vec::new();
    for visit in visits(root, &|kind| kind == "classDeclaration") {
        let nullable = nullable_methods(visit.node);
        if !nullable.is_empty() {
            chained(visit.node, &nullable, &mut hits);
            locals(visit.node, &nullable, &mut hits);
        }
    }
    hits
}

fn nullable_methods(class: &SyntaxNode) -> BTreeSet<String> {
    let mut by_name: BTreeMap<String, bool> = BTreeMap::new();
    let body = members::body(class).map(members::members).unwrap_or_default();
    for member in body {
        let declaration = members::declaration_of(member);
        if declaration.kind != members::METHOD {
            continue;
        }
        let written = text(member);
        let nullable = returns_null(member) && !has_non_null_note(&written);
        let name = first(declaration, "identifier").map(text).unwrap_or_default();
        let entry = by_name.entry(name).or_insert(true);
        *entry = *entry && nullable;
    }
    by_name
        .into_iter()
        .filter_map(|(name, nullable)| nullable.then_some(name))
        .collect()
}

/// Whether the method itself holds a `return null;`: one inside a lambda or a class body nested in
/// it returns from that lambda or method, not from this one.
fn returns_null(node: &SyntaxNode) -> bool {
    node.children.iter().any(|child| {
        !matches!(child.kind.as_str(), "lambdaExpression" | "classBody")
            && (text(child) == "returnnull;" || returns_null(child))
    })
}

/// Whether the text holds `@Nonnull`, `@NonNull` or `@NotNull` as a whole word.
fn has_non_null_note(written: &str) -> bool {
    NON_NULL.iter().any(|name| {
        let note = format!("@{name}");
        written.match_indices(&note).any(|(at, _)| {
            written[at + note.len()..]
                .chars()
                .next()
                .is_none_or(|next| !(next.is_alphanumeric() || next == '_'))
        })
    })
}

fn chained(class: &SyntaxNode, nullable: &BTreeSet<String>, hits: &mut Vec<Hit>) {
    let all = tokens::tokens(&[class]);
    for index in 0..all.len().saturating_sub(1) {
        let name = text(all[index]);
        let call = nullable.contains(&name)
            && text(all[index + 1]) == "("
            && (index == 0 || text(all[index - 1]) != ".");
        let close = if call { closing(&all, index + 1) } else { None };
        if let Some(close) = close
            && close + 1 < all.len()
            && text(all[close + 1]) == "."
        {
            hits.push(hit(all[index], name));
        }
    }
}

fn closing(all: &[&SyntaxNode], open: usize) -> Option<usize> {
    let mut depth = 0_i32;
    for (index, token) in all.iter().enumerate().skip(open) {
        match text(token).as_str() {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ => {}
        }
        if depth == 0 {
            return Some(index);
        }
    }
    None
}

fn locals(class: &SyntaxNode, nullable: &BTreeSet<String>, hits: &mut Vec<Hit>) {
    for block in all_descendants(class) {
        if block.kind != "block" {
            continue;
        }
        let statements = &block.children;
        for (index, statement) in statements.iter().enumerate() {
            for declarator in all_descendants(statement) {
                if declarator.kind == "variableDeclarator" {
                    from_call(declarator, nullable, &statements[index + 1..], hits);
                }
            }
        }
    }
}

fn from_call(
    declarator: &SyntaxNode,
    nullable: &BTreeSet<String>,
    rest: &[SyntaxNode],
    hits: &mut Vec<Hit>,
) {
    let written = text(declarator);
    let (Some(equals), Some(open)) = (written.find('='), written.find('(')) else {
        return;
    };
    if open < equals || !written.ends_with(')') {
        return;
    }
    let method = &written[equals + 1..open];
    let variable = &written[..equals];
    let nodes: Vec<&SyntaxNode> = rest.iter().collect();
    let all = tokens::tokens(&nodes);
    let uses = tokens::uses(&all, variable);
    if nullable.contains(method)
        && !uses.is_empty()
        && !tokens::assigns(&all, variable)
        && uses.iter().all(|used| used.usage == Use::Receiver)
    {
        hits.push(hit(uses[0].token, method));
    }
}

// ---- nonnull-field-init

/// A constructor that leaves a field annotated never to be null unset, or a class with no
/// constructor that leaves one unset, reported at its declaration.
pub fn nonnull_field_init(root: &SyntaxNode) -> Vec<Hit> {
    visits(root, &|kind| kind == "classDeclaration")
        .iter()
        .flat_map(|visit| {
            let mut around = visit.ancestors.clone();
            around.push(visit.node);
            around.extend(visit.node.children.iter().filter(|child| child.kind == "classBody"));
            in_class(root, visit.node, cannot_be_subclassed(&around))
        })
        .collect()
}

fn in_class(root: &SyntaxNode, class: &SyntaxNode, closed: bool) -> Vec<Hit> {
    let entries = entries(class);
    let unset = unset_fields(root, &entries);
    if unset.is_empty() {
        return Vec::new();
    }
    let constructors: Vec<&SyntaxNode> = entries
        .iter()
        .flat_map(|entry| entry.children.iter())
        .filter(|child| child.kind == "memberDeclaration")
        .flat_map(|member| member.children.iter())
        .filter(|child| child.kind == "constructorDeclaration")
        .collect();
    let helpers = helpers(&entries, closed);
    let mut found = Vec::new();
    if constructors.is_empty() {
        found.push(hit(class, ""));
    }
    for constructor in constructors {
        if !delegates(constructor) && !assigns_all(constructor, &unset, &helpers) {
            found.push(hit(constructor, ""));
        }
    }
    found
}

fn entries(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    class
        .children
        .iter()
        .filter(|child| child.kind == "classBody")
        .flat_map(|body| body.children.iter())
        .filter(|child| child.kind == "classBodyDeclaration")
        .collect()
}

fn delegates(constructor: &SyntaxNode) -> bool {
    first(constructor, "block").is_some_and(|block| text(block).starts_with("{this("))
}

/// The methods of the class that no subclass can replace, by name: private or final ones, or any
/// of a final class.
fn helpers<'a>(entries: &[&'a SyntaxNode], closed: bool) -> Vec<((String, usize), &'a SyntaxNode)> {
    entries
        .iter()
        .filter(|entry| {
            let words = holder_modifiers(entry);
            closed || words.iter().any(|w| w == "private" || w == "final")
        })
        .filter_map(|entry| {
            let method = first(entry, "memberDeclaration").and_then(|member| first(member, "methodDeclaration"))?;
            let arity = all_descendants(method).into_iter().filter(|n| matches!(n.kind.as_str(), "formalParameter" | "lastFormalParameter")).count();
            Some(((first(method, "identifier").map(text)?, arity), method))
        })
        .collect()
}

fn parameter_names(method: &SyntaxNode) -> BTreeSet<String> {
    all_descendants(method)
        .into_iter()
        .filter(|node| node.kind == "formalParameter")
        .filter_map(|param| first(param, "variableDeclaratorId"))
        .map(text)
        .collect()
}

/// The helpers, by name and argument count, that the body calls on the object itself and at once:
/// not from a lambda or a class body.
fn called_on_self(body: Option<&SyntaxNode>) -> Vec<(String, usize)> {
    let later: Vec<_> = body
        .into_iter()
        .flat_map(all_descendants)
        .filter(|node| matches!(node.kind.as_str(), "lambdaExpression" | "classBody"))
        .flat_map(all_descendants)
        .map(|node| node.span)
        .collect();
    super::syntax::expressions(body)
        .into_iter()
        .filter(|expression| !later.contains(&expression.span))
        .filter_map(super::flow::call)
        .filter(|call| call.receiver.is_empty() || call.receiver == "this")
        .map(|call| (call.name, call.args.len()))
        .collect()
}

/// Whether the constructor, or a helper it calls on the way, assigns each name.
fn assigns_all(constructor: &SyntaxNode, names: &BTreeSet<String>, helpers: &[((String, usize), &SyntaxNode)]) -> bool {
    let mut bodies = vec![(first(constructor, "block"), parameter_names(constructor))];
    let mut pending = called_on_self(first(constructor, "block"));
    let mut seen = BTreeSet::new();
    while let Some(called) = pending.pop() {
        if !seen.insert(called.clone()) {
            continue;
        }
        for (_, method) in helpers.iter().filter(|(name, _)| *name == called) {
            let body = first(method, "methodBody").and_then(|body| first(body, "block"));
            bodies.push((body, parameter_names(method)));
            pending.extend(called_on_self(body));
        }
    }
    names
        .iter()
        .all(|name| bodies.iter().any(|(body, shadowed)| super::flow::assigns(*body, name, shadowed)))
}

/// The names of the never-null instance fields that no initializer or block sets.
fn unset_fields(root: &SyntaxNode, entries: &[&SyntaxNode]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut set = BTreeSet::new();
    for entry in entries {
        let modifiers: BTreeSet<String> = entry
            .children
            .iter()
            .filter(|child| ["modifier", "classOrInterfaceModifier", "variableModifier"].contains(&child.kind.as_str()))
            .map(text)
            .collect();
        for field in fields(entry) {
            collect(root, entry, &modifiers, field, &mut names, &mut set);
        }
    }
    let blocks = instance_blocks(entries);
    let none = BTreeSet::new();
    names
        .into_iter()
        .filter(|name| !set.contains(name))
        .filter(|name| {
            !blocks
                .iter()
                .any(|block| super::flow::assigns(Some(block), name, &none))
        })
        .collect()
}

/// Whether the annotation is that of an injector, written in full or imported from it.
fn is_injection(root: &SyntaxNode, written: &str, name: &str) -> bool {
    let packages: &[&str] = match name {
        "Inject" => &["javax.inject", "jakarta.inject", "com.google.inject"],
        "Autowired" => &["org.springframework.beans.factory.annotation"],
        _ => return false,
    };
    packages.iter().any(|package| {
        written.starts_with(&format!("@{package}.{name}"))
            || all_descendants(root).iter().any(|node| {
                let import = text(node);
                node.kind == "importDeclaration" && (import == format!("import{package}.{name};") || import == format!("import{package}.*;"))
            }) && !redefines(root, name, packages)
    })
}

fn collect(
    root: &SyntaxNode,
    entry: &SyntaxNode,
    modifiers: &BTreeSet<String>,
    field: &SyntaxNode,
    names: &mut BTreeSet<String>,
    set: &mut BTreeSet<String>,
) {
    let non_null = syntax::annotations(entry)
        .iter()
        .any(|note| NON_NULL.contains(&simple_name(note).as_str()));
    let primitive = first(field, "typeType").is_some_and(syntax::is_primitive);
    // An injector sets the field before anything can read it.
    let injected = syntax::annotations(entry)
        .iter()
        .any(|note| is_injection(root, &text(note), &simple_name(note)));
    if !non_null || primitive || injected || modifiers.contains("static") || modifiers.contains("final") {
        return;
    }
    for declarator in all_descendants(field)
        .into_iter()
        .filter(|node| node.kind == "variableDeclarator")
    {
        let name = first(declarator, "variableDeclaratorId")
            .map(text)
            .unwrap_or_default();
        let initialized = declarator.children.iter().any(|part| text(part) == "=");
        if initialized {
            set.insert(name);
        } else {
            names.insert(name);
        }
    }
}

fn fields(entry: &SyntaxNode) -> Vec<&SyntaxNode> {
    entry
        .children
        .iter()
        .filter(|child| child.kind == "memberDeclaration")
        .flat_map(|member| member.children.iter())
        .filter(|child| child.kind == "fieldDeclaration")
        .collect()
}

fn instance_blocks<'a>(entries: &[&'a SyntaxNode]) -> Vec<&'a SyntaxNode> {
    entries
        .iter()
        .filter(|entry| {
            entry.children.iter().any(|child| child.kind == "block")
                && !entry.children.iter().any(|child| text(child) == "static")
        })
        .flat_map(|entry| entry.children.iter())
        .filter(|child| child.kind == "block")
        .collect()
}
