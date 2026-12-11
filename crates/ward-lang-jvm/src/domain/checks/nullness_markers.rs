//! Java checks on where a nullness annotation is missing or means nothing: on a constructor, on a
//! primitive array, and absent from a method that returns `null`.
use super::annotation_bugs::{NULLABLE, NULLNESS, PRIMITIVES, constructors, declarations, named, simple_name};
use super::jnodes::{imported, kid, members_of};
use super::support::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const TYPES: [&str; 4] = ["classDeclaration", "enumDeclaration", "recordDeclaration", "interfaceDeclaration"];
/// Annotation names that show a file marks its nullness.
const MARKERS: [&str; 4] = ["NullMarked", "NullUnmarked", "NonNullApi", "NonNullByDefault"];
/// The libraries whose `Nullable` applies to the type it stands before, not to the declaration.
const TYPE_USE: [&str; 3] = [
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
    kid(method, "typeTypeOrVoid").is_some_and(|ty| {
        let written = text(ty);
        written != "void" && !PRIMITIVES.contains(&written.as_str()) && all_descendants(ty).iter().all(|n| n.kind != "annotation")
    })
}

/// A method that returns `null` and carries no nullness annotation, in a file that marks nullness
/// elsewhere.
pub fn return_missing_nullable() -> FindBoxed {
    Box::new(|root, _| {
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
                    hits.extend(returns.into_iter().map(|r| Hit::at(r.span)));
                }
            }
        }
        hits
    })
}
