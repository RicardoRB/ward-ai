//! Checks of calls and their results by the resolved targets: a dropped result, a proto string
//! compared by identity, and arrays spread into varargs methods.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::calls::call_match::yields;
use crate::domain::checks::calls::discards::{Mocks, run_for_its_work};
use crate::domain::checks::finder_checks::{Hit, TypedFind, TypedHitFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const OBJECT: &str = "java.lang.Object";
/// Types whose variable-arity methods are signature polymorphic: arguments are not spread.
const POLYMORPHIC: [&str; 2] = ["java.lang.invoke.MethodHandle", "java.lang.invoke.VarHandle"];

fn expressions(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|kind| kind == EXPRESSION)
        .iter()
        .map(|visit| visit.node)
        .collect()
}

/// What `ignored-result` reads.
#[must_use]
pub fn ignored_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call])
}

/// A call statement whose non-void result is dropped, when the method is declared by one of
/// `declaring` (any when empty) and returns one of `returned` (any when empty).
///
/// A call named in `handled_by` attaches a handler to the result, so the result may be dropped.
pub fn ignored_result(
    declaring: BTreeSet<String>,
    returned: BTreeSet<String>,
    handled_by: BTreeSet<String>,
) -> TypedFind {
    Box::new(move |root, types| {
        let mocks = Mocks::of(root);
        visits(root, &|kind| kind == "statement")
            .iter()
            .filter(|visit| !yields(&visit.ancestors))
            .filter(|visit| drops_result(visit.node, types, &declaring, &returned, &handled_by))
            .filter(|visit| {
                let call = &visit.node.children[0];
                !mocks.records(call, next_statement(&visit.ancestors), types)
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}

/// The statement after the one in a block whose ancestors are given.
fn next_statement<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    let [.., block, held] = ancestors else {
        return None;
    };
    let at = block.children.iter().position(|child| std::ptr::eq(child, *held))?;
    block.children.get(at + 1).filter(|next| next.kind == "blockStatement")
}

fn drops_result(
    statement: &SyntaxNode,
    types: &UnitTypeFacts,
    declaring: &BTreeSet<String>,
    returned: &BTreeSet<String>,
    handled_by: &BTreeSet<String>,
) -> bool {
    let [call, _] = statement.children.as_slice() else {
        return false;
    };
    call.kind == EXPRESSION
        && types.call_target(&call.span).is_some_and(|target| {
            if handled_by.contains(&target.name) || run_for_its_work(target) {
                return false;
            }
            let by_wanted = declaring.is_empty()
                || target
                    .declaring_type
                    .as_ref()
                    .is_some_and(|ty| declaring.contains(&ty.name));
            by_wanted
                && target.return_type.as_ref().is_some_and(|ty| {
                    ty.name != "void" && (returned.is_empty() || returned.contains(&ty.name))
                })
        })
}

/// What `proto-string-equality` reads.
#[must_use]
pub fn proto_string_need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Call, FactKind::Type, FactKind::Members],
    )
}

const PROTO_MESSAGES: [&str; 6] = [
    "com.google.protobuf.MessageLiteOrBuilder",
    "com.google.protobuf.MessageOrBuilder",
    "com.google.protobuf.MessageLite",
    "com.google.protobuf.Message",
    "com.google.protobuf.GeneratedMessageLite",
    "com.google.protobuf.GeneratedMessageV3",
];

/// `==` or `!=` where an operand is a string a proto message returned.
pub fn proto_string_equality() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|node| {
                let [left, operator, right] = node.children.as_slice() else {
                    return false;
                };
                matches!(operator.kind.as_str(), "'=='" | "'!='")
                    && (is_proto_string(left, types) || is_proto_string(right, types))
            })
            .map(|node| node.span)
            .collect()
    })
}

fn is_proto_string(operand: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let returns_string = types
        .call_target(&operand.span)
        .and_then(|target| target.return_type.as_ref())
        .is_some_and(|ty| ty.name == "java.lang.String" && ty.array_depth == 0);
    let Some(receiver) = operand.children.first().filter(|c| c.kind == EXPRESSION) else {
        return false;
    };
    let mut known: Vec<&str> = types
        .type_of(&receiver.span)
        .map(|ty| ty.name.as_str())
        .into_iter()
        .collect();
    if let Some(members) = types.members_of(&receiver.span) {
        known.extend(members.ancestors.iter().map(|a| a.name.as_str()));
    }
    returns_string && known.iter().any(|name| PROTO_MESSAGES.contains(name))
}

/// What `vararg-primitive-array` and `confusing-vararg` read.
#[must_use]
pub fn vararg_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

/// A primitive array passed where an `Object...` takes elements, so it is one element.
pub fn vararg_primitive_array() -> TypedFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter(|call| spreads_primitive_array(call, types))
            .map(|call| call.span)
            .collect()
    })
}

fn spreads_primitive_array(call: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(target) = types.call_target(&call.span).filter(|t| t.is_varargs) else {
        return false;
    };
    let polymorphic = target
        .declaring_type
        .as_ref()
        .is_some_and(|declaring| POLYMORPHIC.contains(&declaring.name.as_str()));
    let Some(last) = target.parameters.last().filter(|_| !polymorphic) else {
        return false;
    };
    if last.name != OBJECT || last.array_depth == 0 {
        return false;
    }
    let arguments = arguments_below(call);
    arguments.len() == target.parameters.len()
        && arguments.last().is_some_and(|argument| {
            types
                .type_of(&argument.span)
                .is_some_and(|ty| ty.primitive && ty.array_depth > 0)
        })
}

/// The arguments of the first method call below `call`, as the Java original reads them.
fn arguments_below(call: &SyntaxNode) -> Vec<&SyntaxNode> {
    all_descendants(call)
        .into_iter()
        .find(|node| node.kind == "methodCall")
        .and_then(|invoked| {
            all_descendants(invoked)
                .into_iter()
                .find(|node| node.kind == "expressionList")
        })
        .map(|list| list.children.iter().filter(|c| c.kind == EXPRESSION).collect())
        .unwrap_or_default()
}

/// A `null` or array passed as the last argument to a varargs parameter, read either as the
/// array or as one element; `{value}` is the parameter's element type.
pub fn confusing_vararg() -> TypedHitFind {
    Box::new(|root, types| {
        expressions(root)
            .into_iter()
            .filter_map(|call| confusing_call(call, types).map(|name| Hit::with(call.span, name)))
            .collect()
    })
}

fn confusing_call(call: &SyntaxNode, types: &UnitTypeFacts) -> Option<String> {
    let target = types.call_target(&call.span)?;
    let arguments = call_arguments(call);
    let last = arguments.last()?;
    if !target.is_varargs || generic(target) || arguments.len() != target.parameters.len() {
        return None;
    }
    let expected = &target.parameters[arguments.len() - 1];
    ((text(last) == "null" && !crate::domain::checks::call_readers::takes_only_the_array(expected)) || (array_is_an_element(expected) && subtype_array(last, expected, types)))
        .then(|| expected.name.clone())
}

fn generic(target: &CallTarget) -> bool {
    !target.type_parameters.is_empty() || !target.declaring_type_parameters.is_empty()
}

fn array_is_an_element(expected: &TypeRef) -> bool {
    expected.array_depth > 1
        || ["java.lang.Object", "java.lang.Cloneable", "java.io.Serializable"]
            .contains(&expected.name.as_str())
}

fn subtype_array(last: &SyntaxNode, expected: &TypeRef, types: &UnitTypeFacts) -> bool {
    types.type_of(&last.span).is_some_and(|given| {
        !given.primitive
            && given.array_depth >= expected.array_depth
            && (given.array_depth > expected.array_depth || given.name != expected.name)
    })
}
