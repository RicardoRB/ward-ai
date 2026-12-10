//! The spacing role of a token, from the rule that holds it, its position there and its text
//! (`CSharpRoles`).

use super::parse::text_before;
use ward_analysis_api::domain::ir::SyntaxNode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    None,
    Binary,
    Prefix,
    Postfix,
    CastClose,
    GenericOpen,
    GenericClose,
    Nullable,
    NullConditional,
    ColonSpaced,
    ArrayBrace,
    Spread,
    OperatorName,
    /// A `>` or `>=` of a shift operator the lexer splits, such as `>>=`.
    ShiftPart,
}

/// The role of token `text` at `position` among the children of `context`, whose parent is
/// `parent`.
pub(super) fn role_of(
    context: &SyntaxNode,
    parent: Option<&SyntaxNode>,
    position: usize,
    text: &str,
) -> Role {
    let brace = text == "{" || text == "}";
    match context.kind.as_str() {
        "operator_expression" | "shift_expression" => {
            if position > 0 && !brace { Role::Binary } else { Role::None }
        }
        "unary_expression"
        | "non_sign_unary_expression"
        | "pre_increment_expression"
        | "pre_decrement_expression"
        | "logical_negation_operator" => {
            if position == 0 { Role::Prefix } else { Role::None }
        }
        "type_argument_list" | "type_parameter_list" => match text {
            "<" => Role::GenericOpen,
            ">" => Role::GenericClose,
            _ => Role::None,
        },
        // The parts of a shift operator the lexer splits stay together, as in the fixed 0.12.x formatter.
        "right_shift"
        | "right_shift_assignment"
        | "right_shift_unsigned"
        | "right_shift_unsigned_assignment" => Role::ShiftPart,
        "null_forgiving_operator" => Role::Postfix,
        "nullable_type_annotation" => Role::Nullable,
        "spread_element" | "slice_pattern" => Role::Spread,
        "overloadable_operator" => Role::OperatorName,
        "conditional_expression" if text == "?" || text == ":" => Role::Binary,
        "primary_expression" => primary(position, text),
        "cast_expression" if text == ")" => Role::CastClose,
        "array_initializer" if brace => array_brace(context, parent),
        "class_base"
        | "constructor_initializer"
        | "type_parameter_constraints_clause"
        | "enum_declaration"
            if text == ":" =>
        {
            Role::ColonSpaced
        }
        "null_conditional_member_access" | "null_conditional_element_access" if text == "?" => {
            Role::NullConditional
        }
        _ => Role::None,
    }
}

fn primary(position: usize, text: &str) -> Role {
    if text == "?" {
        Role::NullConditional
    } else if (text == "++" || text == "--") && position > 0 {
        Role::Postfix
    } else {
        Role::None
    }
}

/// A brace of an array initializer, unless it follows `new T` without brackets.
fn array_brace(context: &SyntaxNode, parent: Option<&SyntaxNode>) -> Role {
    match parent {
        Some(creation) if creation.kind == "array_creation_expression" => {
            if text_before(creation, context).contains('[') { Role::ArrayBrace } else { Role::None }
        }
        _ => Role::ArrayBrace,
    }
}
