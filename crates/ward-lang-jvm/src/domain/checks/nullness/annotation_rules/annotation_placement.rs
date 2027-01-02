//! The rules about where a nullness annotation sits.
use super::syntax::{self, first, simple_name};
use super::{Unit, hit, written};
use crate::domain::checks::finder_checks::Hit;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const NULLABLE: &str = "Nullable";

const ANNOTATION: &str = "annotation";

const TYPE_USE_IMPORTS: [&str; 2] = [
    "org.jspecify.annotations.Nullable",
    "org.checkerframework.checker.nullness.qual.Nullable",
];

const ENTRIES: [&str; 4] = [
    "classBodyDeclaration",
    "interfaceBodyDeclaration",
    "formalParameter",
    "localVariableDeclaration",
];

const DECLARING: [&str; 12] = [
    "typeTypeOrVoid",
    "fieldDeclaration",
    "methodDeclaration",
    "memberDeclaration",
    "interfaceMemberDeclaration",
    "interfaceMethodDeclaration",
    "interfaceCommonBodyDeclaration",
    "genericMethodDeclaration",
    "classBodyDeclaration",
    "interfaceBodyDeclaration",
    "formalParameter",
    "localVariableDeclaration",
];

/// Whether the file imports a type-use `Nullable`.
fn imports_type_use(root: &SyntaxNode) -> bool {
    visits(root, &|kind| kind == "importDeclaration")
        .iter()
        .map(|visit| text(visit.node))
        .any(|written| TYPE_USE_IMPORTS.iter().any(|name| written.contains(name)))
}

/// The annotations before a type: its own, and those of the field, parameter, local or method
/// whose type it is. A type nested in type arguments has only its own.
fn leading<'a>(visit: &Visit<'a>) -> Vec<&'a SyntaxNode> {
    let mut notes = syntax::annotations(visit.node);
    for ancestor in visit.ancestors.iter().rev() {
        if !DECLARING.contains(&ancestor.kind.as_str()) {
            break;
        }
        notes.extend(syntax::annotations(ancestor));
        if ENTRIES.contains(&ancestor.kind.as_str()) {
            break;
        }
    }
    notes
}

/// A type-use `@Nullable` that is written before a qualified name, so it marks the outer class.
pub(super) fn wrong_nested_level(unit: &Unit<'_>) -> Vec<Hit> {
    if !imports_type_use(unit.root) {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for visit in visits(unit.root, &|kind| kind == "typeType") {
        let notes = leading(&visit);
        let type_use = |note: &&SyntaxNode| {
            simple_name(note) == NULLABLE && !declaration_only(unit.root, note)
        };
        if notes.iter().any(type_use) && qualified(visit.node) {
            hits.push(hit(notes[0], written(visit.node)));
        }
    }
    hits
}

fn qualified(node: &SyntaxNode) -> bool {
    first(node, "classOrInterfaceType").is_some_and(|named| {
        let head = syntax::base_name(named);
        head.find('.').is_some_and(|at| at > 0)
            && head.chars().next().is_some_and(char::is_uppercase)
            && visits(named, &|kind| kind == ANNOTATION).is_empty()
    })
}

/// A type-use `@Nullable` written on a primitive type.
pub(super) fn annotation_location(unit: &Unit<'_>) -> Vec<Hit> {
    if !imports_type_use(unit.root) {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for visit in visits(unit.root, &|kind| kind == "typeType") {
        if !syntax::is_primitive(visit.node) {
            continue;
        }
        if let Some(note) = leading(&visit)
            .into_iter()
            .find(|note| simple_name(note) == NULLABLE)
        {
            hits.push(hit(note, written(visit.node)));
        }
    }
    hits
}

const DECLARATION_ONLY_PACKAGES: [&str; 4] = [
    "javax.annotation",
    "jakarta.annotation",
    "org.springframework.lang",
    "androidx.annotation",
];

/// Whether `@Nullable` of this file is a declaration annotation, from an import or a qualified
/// name; it then marks the parameter, not the array or its elements.
fn declaration_only(root: &SyntaxNode, note: &SyntaxNode) -> bool {
    let from = |package: &str| DECLARATION_ONLY_PACKAGES.contains(&package);
    let written = text(note);
    if let Some(qualified) = written.trim_start_matches('@').strip_suffix(".Nullable") {
        return from(qualified);
    }
    visits(root, &|kind| kind == "importDeclaration")
        .iter()
        .map(|visit| text(visit.node))
        .any(|import| {
            import
                .strip_prefix("import")
                .and_then(|rest| rest.strip_suffix(";"))
                .and_then(|name| name.strip_suffix(".Nullable"))
                .is_some_and(from)
        })
}

/// A declaration `@Nullable` on a variable-arity parameter. It does not apply to the array or its
/// elements; a type-use one, as in `String @Nullable ... values`, does and is accepted.
pub(super) fn varargs(unit: &Unit<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for visit in visits(unit.root, &|kind| kind == "formalParameter") {
        let dotted = visit.node.children.iter().any(|c| text(c) == "...");
        if !dotted {
            continue;
        }
        hits.extend(
            syntax::annotations(visit.node)
                .into_iter()
                .filter(|note| simple_name(note) == NULLABLE && declaration_only(unit.root, note))
                .map(|note| hit(note, written(visit.node))),
        );
    }
    hits
}
