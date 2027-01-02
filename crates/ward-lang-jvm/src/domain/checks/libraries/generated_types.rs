//! Checks of the code that Protocol Buffers and AutoValue generate: a getter whose value is dropped,
//! the text of a lite message, and the name of a lite enum constant turned back into the constant.
//! The facts must show the generated type's supertypes, otherwise nothing is reported.
use crate::domain::checks::calls::call_facts::is_statement;
use crate::domain::checks::finder_checks::TypedFind;
use crate::domain::checks::type_compat::{expressions, receiver_of};
use crate::domain::checks::call_readers::invoked_name;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::visits;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const STRING: &str = "java.lang.String";
const LITE_MESSAGE: &str = "com.google.protobuf.MessageLite";
const FULL_MESSAGE: &str = "com.google.protobuf.Message";
const LITE_ENUM: &str = "com.google.protobuf.Internal.EnumLite";
const FULL_ENUM: &str = "com.google.protobuf.ProtocolMessageEnum";
const MESSAGE_VIEWS: [&str; 2] = ["com.google.protobuf.MessageOrBuilder", "com.google.protobuf.MessageLiteOrBuilder"];
const AUTO_VALUE: [&str; 1] = ["com.google.auto.value.AutoValue"];
const PLUS: &str = "'+'";

/// What these checks read.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Members],
    )
}

/// Whether the type of `node` is, or extends, one of `wanted` and none of `unwanted`.
fn is_a(node: &SyntaxNode, types: &UnitTypeFacts, wanted: &[&str], unwanted: &[&str]) -> bool {
    let Some(members) = types.members_of(&node.span) else { return false };
    let own = types.type_of(&node.span).map(|t| t.name.as_str());
    let has = |name: &&str| own == Some(*name) || members.ancestors.iter().any(|a| a.name == *name);
    wanted.iter().any(has) && !unwanted.iter().any(has)
}

/// A statement that calls a getter of a protocol buffer message or an abstract accessor of an
/// `AutoValue` class and drops the value.
pub fn ignored_pure_getter() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .iter()
            .filter(|visit| is_statement(visit.node, visit))
            .filter(|visit| getter(visit.node, types))
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn getter(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(target) = types.call_target(&call.span) else { return false };
    let returns_value = target.return_type.as_ref().is_some_and(|r| r.name != "void");
    let name = invoked_name(call);
    let generated_message = (name.starts_with("get") || name.starts_with("has"))
        && target.parameters.len() <= 1
        && receiver_of(call).is_some_and(|receiver| is_a(receiver, types, &MESSAGE_VIEWS, &[]));
    let auto_accessor = target.parameters.is_empty()
        && target.is_abstract == Some(true)
        && target.declaring_annotations.iter().any(|a| AUTO_VALUE.contains(&a.as_str()));
    returns_value && (generated_message || auto_accessor)
}

/// The text of a lite message, written with `toString()` or by joining it to a string.
pub fn lite_proto_to_string() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|node| {
                let lite = |part: &SyntaxNode| is_a(part, types, &[LITE_MESSAGE], &[FULL_MESSAGE]);
                let text_call = invoked_name(node) == "toString" && receiver_of(node).is_some_and(lite);
                let joined = matches!(node.children.as_slice(), [left, op, right] if op.kind == PLUS && (is_string(left, types) && lite(right) || is_string(right, types) && lite(left)));
                text_call || joined
            })
            .map(|node| node.span)
            .collect()
    })
}

fn is_string(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.type_of(&node.span).is_some_and(|t| t.name == STRING && t.array_depth == 0)
}

/// `valueOf(String)` of a lite enum.
pub fn lite_enum_value_of() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| {
                types.call_target(&call.span).is_some_and(|target| {
                    target.name == "valueOf"
                        && target.is_static
                        && matches!(target.parameters.as_slice(), [only] if only.name == STRING)
                        && is_a(call, types, &[LITE_ENUM], &[FULL_ENUM])
                })
            })
            .map(|call| call.span)
            .collect()
    })
}
