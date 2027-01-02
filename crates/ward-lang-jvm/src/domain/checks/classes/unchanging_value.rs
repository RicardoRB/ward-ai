//! Whether a call on a value answers the same however often it is made: a `String`, a boxed
//! primitive, an enum without constant bodies and a record of such values.
use crate::domain::checks::jnodes::{kids, name};
use crate::domain::checks::shadowing::redefines;
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};

/// The immutable classes of `java.lang` whose values the rule trusts.
const VALUES: [&str; 9] = ["String", "Boolean", "Byte", "Short", "Character", "Integer", "Long", "Float", "Double"];
const PRIMITIVES: [&str; 8] = ["boolean", "byte", "short", "char", "int", "long", "float", "double"];
/// The methods of `Object` that an enum or a record derives from its own values.
const DERIVED: [&str; 2] = ["toString", "hashCode"];
const TYPES: [&str; 4] = ["classDeclaration", "interfaceDeclaration", "enumDeclaration", "recordDeclaration"];

/// How deep the values that a record holds are followed.
const DEPTH: usize = 4;

/// Whether `method` of `receiver` reads only a value that cannot change. An enum or a record counts
/// when it is of the JDK, for an enum, or declared in this file, where its methods can be read.
pub(super) fn unchanging(root: &SyntaxNode, receiver: &SyntaxNode, method: &str, types: &UnitTypeFacts) -> bool {
    let Some(ty) = types.type_of(&receiver.span).filter(|ty| ty.array_depth == 0) else {
        return false;
    };
    if ty.name.strip_prefix("java.lang.").is_some_and(|simple| VALUES.contains(&simple)) {
        return true;
    }
    let Some(shape) = types.shape_of(&receiver.span) else {
        return false;
    };
    if ty.name.starts_with("java.") {
        return shape.kind == TypeKind::Enum && shape.is_final;
    }
    let wanted = ty.name.replace('$', ".");
    declared_values(root)
        .into_iter()
        .find(|(qualified, _)| *qualified == wanted)
        .is_some_and(|(_, declaration)| keeps_its_value(root, declaration, method, DEPTH))
}

/// The enums and records of the file with their qualified names.
fn declared_values(root: &SyntaxNode) -> Vec<(String, &SyntaxNode)> {
    let package = root.child("packageDeclaration").and_then(|p| p.child("qualifiedName")).map(|n| format!("{}.", text(n))).unwrap_or_default();
    visits(root, &|kind| kind == "enumDeclaration" || kind == "recordDeclaration")
        .into_iter()
        .map(|visit| (format!("{package}{}", nested_name(&visit)), visit.node))
        .collect()
}

fn nested_name(visit: &Visit<'_>) -> String {
    let around = visit.ancestors.iter().copied().filter(|node| TYPES.contains(&node.kind.as_str()));
    around.chain([visit.node]).map(name).collect::<Vec<_>>().join(".")
}

fn keeps_its_value(root: &SyntaxNode, declaration: &SyntaxNode, method: &str, depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return false;
    };
    let mut held = Vec::new();
    for field in all_descendants(declaration).into_iter().filter(|n| n.kind == "classBodyDeclaration") {
        let Some(field_declaration) = field.child("memberDeclaration").and_then(|m| m.child("fieldDeclaration")) else {
            continue;
        };
        let written = field.children.iter().filter(|c| c.kind == "modifier").map(text).collect::<Vec<_>>();
        if written.iter().any(|word| word == "static") {
            continue;
        }
        if !written.iter().any(|word| word == "final") {
            return false;
        }
        held.extend(field_declaration.child("typeType").map(text));
    }
    let components: Vec<&SyntaxNode> = all_descendants(declaration).into_iter().filter(|n| n.kind == "recordComponent").collect();
    held.extend(components.iter().filter_map(|c| c.child("typeType").map(text)));
    let constant_bodies = all_descendants(declaration).iter().any(|n| n.kind == "enumConstant" && n.child("classBody").is_some());
    let derived = DERIVED.contains(&method) || components.iter().any(|c| name(c) == method);
    !constant_bodies
        && held.iter().all(|ty| unchanging_type(root, ty, depth))
        && answers_from_itself(declaration, method, derived)
        && DERIVED.iter().all(|other| answers_from_itself(declaration, other, true))
}

fn unchanging_type(root: &SyntaxNode, written: &str, depth: usize) -> bool {
    if PRIMITIVES.contains(&written) {
        return true;
    }
    let simple = written.strip_prefix("java.lang.").unwrap_or(written);
    if VALUES.contains(&simple) && !redefines(root, simple, &["java.lang"]) {
        return true;
    }
    let suffix = format!(".{written}");
    let mut named = declared_values(root)
        .into_iter()
        .filter(|(qualified, _)| qualified == written || qualified.ends_with(&suffix))
        .peekable();
    named.peek().is_some() && named.all(|(_, declaration)| keeps_its_value(root, declaration, "toString", depth))
}

/// Whether every method `method` without parameters that the type declares only returns a literal
/// or one of the type's own values; where it declares none, `derived` says whether the one it gets
/// reads the values alone.
fn answers_from_itself(declaration: &SyntaxNode, method: &str, derived: bool) -> bool {
    let own = own_names(declaration);
    let declared: Vec<&SyntaxNode> = all_descendants(declaration)
        .into_iter()
        .filter(|n| n.kind == "methodDeclaration" && name(n) == method)
        .collect();
    if declared.is_empty() {
        return derived;
    }
    declared.iter().all(|found| returns_own(found, &own))
}

/// The record components and instance fields of the type.
fn own_names(declaration: &SyntaxNode) -> Vec<String> {
    let components = all_descendants(declaration).into_iter().filter(|n| n.kind == "recordComponent").map(name);
    let fields = all_descendants(declaration)
        .into_iter()
        .filter(|n| n.kind == "fieldDeclaration")
        .flat_map(all_descendants)
        .filter(|n| n.kind == "variableDeclaratorId")
        .map(text);
    components.chain(fields).collect()
}

fn returns_own(method: &SyntaxNode, own: &[String]) -> bool {
    let statements = method.child("methodBody")
        .and_then(|body| body.child("block"))
        .map(|block| kids(block, "blockStatement"))
        .unwrap_or_default();
    let [only] = statements.as_slice() else {
        return false;
    };
    let Some(statement) = only.child("statement") else {
        return false;
    };
    let returned = statement.children.first().is_some_and(|c| text(c) == "return").then(|| statement.child("expression")).flatten();
    returned.is_some_and(|value| {
        let written = text(value);
        let field = written.strip_prefix("this.").unwrap_or(&written);
        own.iter().any(|one| one == field) || is_literal(value)
    })
}

fn is_literal(expression: &SyntaxNode) -> bool {
    matches!(expression.children.as_slice(), [primary] if primary.kind == "primary" && primary.children.first().is_some_and(|c| c.kind == "literal"))
}
