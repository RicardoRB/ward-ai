//! The typed check of numbers assigned to enum-typed targets.

use super::{EXPRESSION, TypedFind, is_number_text, type_of};
use crate::domain::checks::lint::text::{is_token, nodes_of, text_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeKind, UnitTypeFacts};
use ward_analysis_engine::domain::rule::RuleMatch;

const BITWISE: [&str; 5] = ["|", "&", "^", "<<", ">>"];

/// Reports a value of type `number`, or a number literal, that is assigned to a variable declared
/// with an enum of the same file or to a target whose type is an enum.
#[derive(Debug, Clone)]
pub struct EnumAssignmentCheck {
    message: String,
}

impl EnumAssignmentCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn is_number(types: &UnitTypeFacts, value: &SyntaxNode) -> bool {
    let bitwise = matches!(value.children.as_slice(), [_, operator, _] if BITWISE.iter().any(|token| is_token(Some(operator), token)));
    !bitwise && type_of(types, value).is_some_and(|ty| ty.array_depth == 0 && (ty.name == "number" || is_number_text(&ty.name)))
}

/// The names of the enums the unit declares.
fn enum_names(root: &SyntaxNode) -> Vec<String> {
    nodes_of(root, "enumDeclaration")
        .into_iter()
        .flat_map(|declaration| declaration.children.iter().filter(|child| child.kind == "identifier").map(text_of))
        .collect()
}

impl TypedFind for EnumAssignmentCheck {
    fn kinds(&self) -> Vec<FactKind> {
        vec![FactKind::Type, FactKind::Shape]
    }

    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let enums = enum_names(root);
        let declared = nodes_of(root, "variableDeclaration").into_iter().filter_map(|declaration| match declaration.children.as_slice() {
            [_, annotation, equals, value] if annotation.kind == "typeAnnotation" && is_token(Some(equals), "=") => {
                let name = text_of(annotation);
                enums.contains(&name.trim_start_matches(':').trim().to_owned()).then_some(value)
            }
            _ => None,
        });
        let assigned = nodes_of(root, EXPRESSION).into_iter().filter_map(|node| match node.children.as_slice() {
            [target, operator, value]
                if is_token(Some(operator), "=") && types.shape_of(&target.span).is_some_and(|shape| shape.kind == TypeKind::Enum) =>
            {
                Some(value)
            }
            _ => None,
        });
        declared
            .chain(assigned)
            .filter(|value| is_number(types, value))
            .map(|value| RuleMatch::at(value.span, self.message.clone()))
            .collect()
    }
}
