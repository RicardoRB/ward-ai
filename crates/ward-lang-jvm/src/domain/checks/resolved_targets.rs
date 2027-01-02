//! What the facts say about the call at a node and about the type of an enum.
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{
    TypeKind, UnitTypeFacts,
};

pub(crate) fn is_enum(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types
        .shape_of(&node.span)
        .is_some_and(|shape| shape.kind == TypeKind::Enum)
}

pub(crate) fn called_name<'a>(node: &SyntaxNode, types: &'a UnitTypeFacts) -> Option<&'a str> {
    types.call_target(&node.span).map(|call| call.name.as_str())
}

pub(crate) fn declaring_type<'a>(node: &SyntaxNode, types: &'a UnitTypeFacts) -> Option<&'a str> {
    types
        .call_target(&node.span)
        .and_then(|call| call.declaring_type.as_ref())
        .map(|ty| ty.name.as_str())
}
