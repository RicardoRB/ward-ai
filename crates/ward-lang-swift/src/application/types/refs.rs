//! The type a type syntax or a binding names, as `SwiftTypeRefs` and `SwiftTypeExpressions` find it:
//! a project type, or a standard type by its plain name.
use super::index::Index;
use super::syntax::{has_child, outermost, path_of, type_child};
use crate::domain::checks::trees::{child, text_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeKind, TypeRef};

const STANDARD_TYPES: [&str; 10] = ["Int", "Double", "Float", "String", "Bool", "Character", "Array", "Dictionary", "Set", "Optional"];
const SINGLE_CHILD_WRAPPERS: [&str; 6] = ["expression", "prefix_expression", "postfix_expression", "primary_expression", "literal_expression", "literal"];

fn named(name: &str, arguments: Vec<TypeRef>) -> TypeRef {
    TypeRef { name: name.to_owned(), arguments, array_depth: 0, primitive: false }
}

/// The type `node` names: a type identifier, a wrapped type or an array type.
pub(super) fn type_of(index: &Index, node: &SyntaxNode, file: &str, scope: &str) -> Option<TypeRef> {
    match node.kind.as_str() {
        "type_identifier" => identifier(index, node, file, scope),
        "type_" => {
            let inner = type_of(index, type_child(node)?, file, scope)?;
            Some(if has_child(node, "'?'") { named("Optional", vec![inner]) } else { inner })
        }
        "array_type" => Some(named("Array", vec![type_of(index, type_child(node)?, file, scope)?])),
        _ => None,
    }
}

fn identifier(index: &Index, node: &SyntaxNode, file: &str, scope: &str) -> Option<TypeRef> {
    let path = path_of(node);
    let arguments = arguments(index, node, path.len(), file, scope)?;
    if let Some(decl) = index.resolve(file, scope, &path) {
        return Some(TypeRef { arguments, ..index.plain_ref(decl) });
    }
    match &path[..] {
        [only] if STANDARD_TYPES.contains(&only.as_str()) => Some(named(only, arguments)),
        _ => None,
    }
}

fn arguments(index: &Index, node: &SyntaxNode, segments: usize, file: &str, scope: &str) -> Option<Vec<TypeRef>> {
    let clauses = outermost(node, "generic_argument_clause");
    let Some(clause) = clauses.first() else {
        return Some(Vec::new());
    };
    if segments != 1 {
        return None;
    }
    outermost(clause, "generic_argument").into_iter().map(|argument| type_of(index, type_child(argument)?, file, scope)).collect()
}

/// The type of a `pattern_initializer`: its annotation, else its literal or constructor value.
pub(super) fn binding_type(index: &Index, binding: &SyntaxNode, file: &str, scope: &str) -> Option<TypeRef> {
    if let Some(annotation) = child(binding, "pattern").and_then(|pattern| child(pattern, "type_annotation")) {
        return type_of(index, type_child(annotation)?, file, scope);
    }
    let expression = child(binding, "initializer").and_then(|initializer| child(initializer, "expression"))?;
    literal_type(expression).or_else(|| constructor_type(index, expression, file, scope))
}

/// The type a call of a non-generic, non-protocol type's initializer makes.
pub(super) fn constructor_type(index: &Index, expression: &SyntaxNode, file: &str, scope: &str) -> Option<TypeRef> {
    let decl = index.resolve(file, scope, &[constructed_name(expression)?])?;
    let found = &index.decl(decl).ty;
    (found.kind != TypeKind::Interface && !found.is_generic).then(|| index.plain_ref(decl))
}

/// The plain name that the call `expression` calls, which may be a type's initializer.
pub(super) fn constructed_name(expression: &SyntaxNode) -> Option<String> {
    let mut node = expression;
    while matches!(node.kind.as_str(), "expression" | "prefix_expression") && node.children.len() == 1 {
        node = &node.children[0];
    }
    let call = node.kind == "postfix_expression" && node.children.len() == 2 && has_child(node, "function_call_argument_clause");
    if call { callee_name(&node.children[0]) } else { None }
}

fn callee_name(callee: &SyntaxNode) -> Option<String> {
    let [primary] = &callee.children[..] else {
        return None;
    };
    let [name] = &primary.children[..] else {
        return None;
    };
    let plain = callee.kind == "postfix_expression" && primary.kind == "primary_expression" && name.kind == "declaration_identifier" && name.children.len() == 1;
    plain.then(|| text_of(name))
}

fn literal_type(expression: &SyntaxNode) -> Option<TypeRef> {
    let mut node = expression;
    while SINGLE_CHILD_WRAPPERS.contains(&node.kind.as_str()) && node.children.len() == 1 {
        node = &node.children[0];
    }
    match node.kind.as_str() {
        "string_literal" => Some(named("String", Vec::new())),
        "boolean_literal" => Some(named("Bool", Vec::new())),
        "numeric_literal" if has_child(node, "integer_literal") => Some(named("Int", Vec::new())),
        "numeric_literal" if has_child(node, "Floating_point_literal") => Some(named("Double", Vec::new())),
        _ => None,
    }
}
