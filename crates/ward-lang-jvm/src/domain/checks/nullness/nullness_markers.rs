//! Java checks on where a nullness annotation is missing or means nothing: on a constructor, on a
//! primitive array, and absent from a method that returns `null`.
use crate::domain::tree_shapes::{ASSIGNMENT_PARTS, BINARY_PARTS};
use crate::domain::checks::annotations::annotation_bugs::{NULLABLE, NULLNESS, PRIMITIVES, constructors, declarations, named, simple_name};
use crate::domain::checks::jnodes::{imported, members_of, resolves};
use super::annotation_rules::{after_failure, holds};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, TypedFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The index of the statement a guard runs: `if`, `(`, the condition, `)` and then the statement.
const THEN_INDEX: usize = 4;

const TYPES: [&str; 4] = ["classDeclaration", "enumDeclaration", "recordDeclaration", "interfaceDeclaration"];
/// Annotation names that show a file marks its nullness.
const MARKERS: [&str; 4] = ["NullMarked", "NullUnmarked", "NonNullApi", "NonNullByDefault"];
/// The libraries whose `Nullable` applies to the type it stands before, not to the declaration.
pub(super) const TYPE_USE: [&str; 3] = [
    "org.jspecify.annotations.Nullable",
    "org.checkerframework.checker.nullness.qual.Nullable",
    "org.eclipse.jdt.annotation.Nullable",
];

/// A nullness annotation on a constructor, which never returns `null`.
pub fn nullable_constructor() -> FindBoxed {
    Box::new(|root, _| {
        constructors(root)
            .into_iter()
            .flat_map(|(holder, _)| named(holder, &NULLABLE))
            .map(|a| Hit::at(a.span))
            .collect()
    })
}

/// Annotations that apply to the declaration only: on an array they say that the array may be
/// `null`, which is what a primitive array can be.
const DECLARATION_ONLY: [&str; 7] = [
    "javax.annotation.Nullable",
    "jakarta.annotation.Nullable",
    "androidx.annotation.Nullable",
    "android.support.annotation.Nullable",
    "edu.umd.cs.findbugs.annotations.Nullable",
    "org.springframework.lang.Nullable",
    "reactor.util.annotation.Nullable",
];

fn declaration_only(imports: &BTreeSet<String>, annotation: &SyntaxNode) -> bool {
    let written = text(annotation);
    let name = written.trim_start_matches('@').split('(').next().unwrap_or_default();
    DECLARATION_ONLY
        .iter()
        .any(|full| name == *full || (imports.contains(*full) && full.ends_with(&format!(".{name}"))))
}

fn primitive_array(written: &str) -> bool {
    let element = written.trim_end_matches("[]");
    element.len() < written.len() && PRIMITIVES.contains(&element)
}

/// A nullable annotation on a primitive array. A type-use annotation marks the element type; for
/// a declaration annotation it is the array that may be null, so a file with no type-use import
/// gets a low finding.
pub fn nullable_primitive_array() -> FindBoxed {
    Box::new(|root, _| {
        let imports = imported(root);
        let type_use = TYPE_USE.iter().any(|name| imports.contains(*name));
        declarations(root)
            .into_iter()
            .filter(|d| primitive_array(&text(d.ty)))
            .flat_map(|d| d.annotations.into_iter().filter(|a| NULLABLE.contains(&simple_name(a).as_str())))
            .filter(|a| !declaration_only(&imports, a))
            .map(|a| if type_use { Hit::at(a.span) } else { Hit::at(a.span).low() })
            .collect()
    })
}

fn marks_nullness(root: &SyntaxNode) -> bool {
    imported(root).iter().any(|name| {
        let last = name.rsplit('.').next().unwrap_or_default();
        NULLNESS.contains(&last) || MARKERS.contains(&last) || (last == "*" && name.contains("jspecify"))
    })
}

/// The `return null;` statements of a body, leaving out lambdas and the classes declared inside.
fn null_returns<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    for child in &node.children {
        if matches!(child.kind.as_str(), "lambdaExpression" | "classBody") {
            continue;
        }
        let returns_null = child.kind == "statement"
            && child.children.first().is_some_and(|c| c.kind == "'return'")
            && child.children.get(1).is_some_and(|e| text(e) == "null");
        if returns_null {
            found.push(child);
        }
        null_returns(child, found);
    }
}

fn returns_reference(method: &SyntaxNode) -> bool {
    method.child("typeTypeOrVoid").is_some_and(|ty| {
        let written = text(ty);
        written != "void" && !PRIMITIVES.contains(&written.as_str()) && all_descendants(ty).iter().all(|n| n.kind != "annotation")
    })
}

/// A method that returns `null` and carries no nullness annotation, in a file that marks nullness
/// elsewhere. A `return null` after a call that never returns only satisfies the compiler and is
/// never run.
pub fn return_missing_nullable() -> TypedFind {
    Box::new(|root, facts| {
        if !marks_nullness(root) {
            return Vec::new();
        }
        let mut hits = Vec::new();
        for declared in visits(root, &|k| TYPES.contains(&k)) {
            for member in members_of(declared.node) {
                let unmarked = named(member.holder, &NULLNESS).is_empty();
                if member.node.kind == "methodDeclaration" && unmarked && returns_reference(member.node) {
                    let mut returns = Vec::new();
                    null_returns(member.node, &mut returns);
                    let dead = after_failure(Some(member.node), facts);
                    let run = returns.into_iter().filter(|r| !dead.iter().any(|span| holds(span, r)));
                    hits.extend(run.map(|r| r.span));
                }
            }
        }
        hits
    })
}

fn parameters(method: &SyntaxNode) -> Vec<&SyntaxNode> {
    method.child("formalParameters")
        .map(|list| visits(list, &|k| k == "formalParameter").into_iter().map(|v| v.node).collect())
        .unwrap_or_default()
}

/// The annotated-or-not members of the types of a file that mark their nullness, as the holder
/// that carries the modifiers and the declaration.
fn members<'a>(root: &'a SyntaxNode, kinds: &[&str]) -> Vec<crate::domain::checks::jnodes::Member<'a>> {
    if !marks_nullness(root) {
        return Vec::new();
    }
    visits(root, &|k| TYPES.contains(&k))
        .into_iter()
        .flat_map(|declared| members_of(declared.node))
        .filter(|member| kinds.contains(&member.node.kind.as_str()))
        .collect()
}

fn type_of_parameter(parameter: &SyntaxNode) -> String {
    parameter.child("typeType").map(text).unwrap_or_default()
}

/// The parameter of `equals(Object)` with no nullness annotation, in a file that marks nullness
/// elsewhere: `equals` takes any value, `null` included.
pub fn equals_missing_nullable() -> FindBoxed {
    Box::new(|root, _| {
        members(root, &["methodDeclaration"])
            .into_iter()
            .filter(|m| m.node.child("identifier").is_some_and(|n| text(n) == "equals"))
            .filter_map(|m| match parameters(m.node).as_slice() {
                [only] if crate::domain::checks::jnodes::is_object(&type_of_parameter(only)) && named(only, &NULLNESS).is_empty() => Some(Hit::at(only.span)),
                _ => None,
            })
            .collect()
    })
}

fn is_null(node: &SyntaxNode) -> bool {
    text(node) == "null"
}

/// The comparisons of `name` with `null` in `body`: `(comparison, enclosing if statement)`.
fn null_comparisons<'a>(body: &'a SyntaxNode, name: &str) -> Vec<(&'a SyntaxNode, Option<&'a SyntaxNode>)> {
    visits(body, &|k| k == "expression")
        .into_iter()
        .filter(|v| {
            let parts = &v.node.children;
            parts.len() == BINARY_PARTS
                && matches!(parts[1].kind.as_str(), "'=='" | "'!='")
                && ((text(&parts[0]) == name && is_null(&parts[2])) || (is_null(&parts[0]) && text(&parts[2]) == name))
        })
        .map(|v| {
            let condition = v.ancestors.iter().rev().find(|a| a.kind == "statement" && a.children.first().is_some_and(|c| c.kind == "'if'")).copied();
            (v.node, condition)
        })
        .collect()
}

/// Whether the comparison only guards a `throw`, which rejects `null` instead of handling it.
fn guards_throw(guard: Option<&SyntaxNode>) -> bool {
    guard
        .and_then(|statement| statement.children.get(THEN_INDEX))
        .is_some_and(|then| all_descendants(then).into_iter().any(|n| n.kind == "'throw'"))
}

/// Whether the comparison at `offset` can read a value the body assigned to `name`: the assignment
/// comes before it, or both sit in one loop, where a later pass reads what an earlier one assigned.
fn assigned_before(body: &SyntaxNode, name: &str, offset: usize) -> bool {
    let assigns: Vec<usize> = all_descendants(body)
        .into_iter()
        .filter(|n| n.kind == "expression" && n.children.len() == ASSIGNMENT_PARTS && n.children[1].kind == "'='" && text(&n.children[0]) == name)
        .map(|n| n.span.start_offset())
        .collect();
    let spans = |n: &SyntaxNode| (n.span.start_offset(), n.span.end_offset());
    let in_loop = |n: &&SyntaxNode| {
        let (start, end) = spans(n);
        let looped = n.kind == "statement" && n.children.first().is_some_and(|c| matches!(c.kind.as_str(), "'for'" | "'while'" | "'do'"));
        looped && (start..end).contains(&offset) && assigns.iter().any(|a| (start..end).contains(a))
    };
    assigns.iter().any(|a| *a < offset) || all_descendants(body).iter().any(in_loop)
}

/// A reference parameter with no nullness annotation that the body compares with `null`, in a file
/// that marks nullness elsewhere. A comparison that only guards a `throw` is a precondition, and one
/// after the body assigned the parameter reads the new value, not the argument.
pub fn parameter_missing_nullable() -> FindBoxed {
    Box::new(|root, _| {
        members(root, &["methodDeclaration", "constructorDeclaration"])
            .into_iter()
            .flat_map(|m| {
                parameters(m.node).into_iter().filter_map(move |parameter| {
                    let id = parameter.child("variableDeclaratorId").map(text)?;
                    let primitive = PRIMITIVES.contains(&type_of_parameter(parameter).as_str());
                    let handled = null_comparisons(m.node, &id)
                        .into_iter()
                        .any(|(compared, guard)| !guards_throw(guard) && !assigned_before(m.node, &id, compared.span.start_offset()));
                    (!primitive && named(parameter, &NULLNESS).is_empty() && handled).then(|| Hit::at(parameter.span))
                })
            })
            .collect()
    })
}

/// The names the type assigns `null` to, as `name` or `this.name`.
fn nulled_names(class: &SyntaxNode) -> Vec<String> {
    all_descendants(class)
        .into_iter()
        .filter(|n| n.kind == "expression" && n.children.len() == ASSIGNMENT_PARTS && n.children[1].kind == "'='" && is_null(&n.children[2]))
        .map(|n| text(&n.children[0]))
        .map(|target| target.strip_prefix("this.").unwrap_or(&target).to_owned())
        .collect()
}

/// Whether the declared type carries a type-use nullness annotation, as in `byte @Nullable []`.
fn annotated_type(declaration: &SyntaxNode) -> bool {
    declaration.child("typeType")
        .is_some_and(|ty| all_descendants(ty).into_iter().any(|n| n.kind == "annotation" && NULLNESS.contains(&simple_name(n).as_str())))
}

/// A reference field with no nullness annotation that is set to `null`, by its initializer or by
/// an assignment in the type, in a file that marks nullness elsewhere.
pub fn field_missing_nullable() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        if !marks_nullness(root) {
            return hits;
        }
        for declared in visits(root, &|k| TYPES.contains(&k)) {
            let nulled = nulled_names(declared.node);
            for member in members_of(declared.node).into_iter().filter(|m| m.node.kind == "fieldDeclaration") {
                let primitive = member.node.child("typeType").is_some_and(|t| PRIMITIVES.contains(&text(t).as_str()));
                let set_null = all_descendants(member.node).into_iter().filter(|n| n.kind == "variableDeclarator").any(|d| {
                    let id = d.child("variableDeclaratorId").map(text).unwrap_or_default();
                    d.children.last().is_some_and(|init| init.kind == "variableInitializer" && is_null(init)) || nulled.contains(&id)
                });
                if !primitive && set_null && named(member.holder, &NULLNESS).is_empty() && !annotated_type(member.node) {
                    hits.push(Hit::at(member.node.span));
                }
            }
        }
        hits
    })
}

/// A method that returns `Void` with no nullness annotation, in a file that marks nullness
/// elsewhere: the only value of `Void` is `null`.
pub fn void_missing_nullable() -> FindBoxed {
    Box::new(|root, _| {
        members(root, &["methodDeclaration"])
            .into_iter()
            .filter(|m| named(m.holder, &NULLNESS).is_empty())
            .filter_map(|m| m.node.child("typeTypeOrVoid").filter(|ty| text(ty) == "Void" && all_descendants(ty).iter().all(|n| n.kind != "annotation")))
            .map(|ty| Hit::at(ty.span))
            .collect()
    })
}

const COLLECTIONS: [&str; 10] = ["Collection", "List", "Set", "Map", "SortedSet", "SortedMap", "NavigableSet", "NavigableMap", "Queue", "Deque"];

/// A method that returns a collection type and `null`, with no nullness annotation. A collection
/// type that the file imports from `java.util` is certain; one only written by name is low.
pub fn returns_null_collection() -> FindBoxed {
    Box::new(|root, _| {
        let imports = imported(root);
        let mut hits = Vec::new();
        for declared in visits(root, &|k| TYPES.contains(&k)) {
            for member in members_of(declared.node) {
                let Some(ty) = member.node.child("typeTypeOrVoid").filter(|_| member.node.kind == "methodDeclaration") else { continue };
                let written = text(ty);
                let bare = written.split('<').next().unwrap_or_default();
                let simple = bare.rsplit('.').next().unwrap_or_default();
                if !COLLECTIONS.contains(&simple) || !named(member.holder, &NULLNESS).is_empty() {
                    continue;
                }
                let certain = bare.starts_with("java.util.") || resolves(&imports, simple, &format!("java.util.{simple}"));
                let mut returns = Vec::new();
                null_returns(member.node, &mut returns);
                hits.extend(returns.into_iter().map(|r| if certain { Hit::at(r.span) } else { Hit::at(r.span).low() }));
            }
        }
        hits
    })
}
