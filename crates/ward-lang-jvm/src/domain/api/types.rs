//! Java type nodes to [`JType`]: primitives, class types with arguments, arrays, variables.

use super::jtype::{JType, TypeParameter};
use super::scope::TypeScope;
use super::syntax::{child, children, has_token, name_of, text, token};
use ward_analysis_api::domain::ir::SyntaxNode;

const TYPE_TYPE: &str = "typeType";

pub(super) fn type_of(node: &SyntaxNode, scope: &TypeScope) -> Option<JType> {
    let base = node.children.iter().find_map(|c| base(c, scope))?;
    Some(JType::array_of(base, dimensions(node)))
}

/// The number of `[` tokens directly under `node`.
pub(super) fn dimensions(node: &SyntaxNode) -> usize {
    node.children.iter().filter(|c| token(c) == "[").count()
}

fn base(node: &SyntaxNode, scope: &TypeScope) -> Option<JType> {
    match node.kind.as_str() {
        "primitiveType" => Some(JType::Primitive(text(node))),
        "classOrInterfaceType" => child(node, "classType").and_then(|c| class_type(c, scope)),
        _ => None,
    }
}

pub(super) fn type_or_void(node: &SyntaxNode, scope: &TypeScope) -> Option<JType> {
    child(node, TYPE_TYPE)
        .and_then(|t| type_of(t, scope))
        .or_else(|| Some(JType::Primitive("void".to_owned())))
}

fn class_type(node: &SyntaxNode, scope: &TypeScope) -> Option<JType> {
    let segments: Vec<String> = node.children.iter().flat_map(segments).collect();
    if let [only] = segments.as_slice()
        && scope.is_variable(only)
    {
        return Some(JType::Variable(only.clone()));
    }
    let arguments = last_arguments(node, scope);
    scope
        .resolve(&segments)
        .map(|name| JType::Class { name, arguments })
}

fn segments(node: &SyntaxNode) -> Vec<String> {
    match node.kind.as_str() {
        "packageName" => children(node, "identifier").into_iter().map(text).collect(),
        "typeIdentifier" => vec![text(node)],
        _ => Vec::new(),
    }
}

fn last_arguments(node: &SyntaxNode, scope: &TypeScope) -> Vec<JType> {
    let last_name = node
        .children
        .iter()
        .rposition(|c| c.kind == "typeIdentifier");
    let skip = last_name.map_or(0, |index| index + 1);
    node.children
        .iter()
        .skip(skip)
        .find(|c| c.kind == "typeArguments")
        .map(|arguments| type_arguments(arguments, scope))
        .unwrap_or_default()
}

fn type_arguments(node: &SyntaxNode, scope: &TypeScope) -> Vec<JType> {
    let resolved: Option<Vec<JType>> = children(node, "typeArgument")
        .into_iter()
        .map(|argument| argument_of(argument, scope))
        .collect();
    resolved.unwrap_or_default()
}

fn argument_of(node: &SyntaxNode, scope: &TypeScope) -> Option<JType> {
    let written = child(node, TYPE_TYPE);
    if !has_token(node, "?") {
        return written.and_then(|t| type_of(t, scope));
    }
    let Some(written) = written else {
        return Some(JType::Wildcard {
            bound: None,
            upper: true,
        });
    };
    type_of(written, scope).map(|bound| JType::Wildcard {
        bound: Some(Box::new(bound)),
        upper: has_token(node, "extends"),
    })
}

pub(super) fn type_list(node: &SyntaxNode, scope: &TypeScope) -> Vec<JType> {
    children(node, TYPE_TYPE)
        .into_iter()
        .filter_map(|t| type_of(t, scope))
        .collect()
}

/// The type parameters `node` declares, with their bounds.
pub(super) fn type_parameters(node: &SyntaxNode, scope: &TypeScope) -> Vec<TypeParameter> {
    let declared = child(node, "typeParameters")
        .map(|found| children(found, "typeParameter"))
        .unwrap_or_default();
    let names: Vec<String> = declared.iter().map(|p| name_of(p)).collect();
    let inner = scope.with_variables(&names);
    declared
        .into_iter()
        .map(|parameter| TypeParameter {
            name: name_of(parameter),
            bounds: child(parameter, "typeBound")
                .map(|bound| type_list(bound, &inner))
                .unwrap_or_default(),
        })
        .collect()
}
