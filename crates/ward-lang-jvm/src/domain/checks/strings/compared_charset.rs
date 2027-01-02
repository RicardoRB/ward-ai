//! A call without a charset that a comparison holds against one naming
//! `Charset.defaultCharset()`: the code asks whether the default is what it says. An empty text has
//! no bytes in any charset.
use crate::domain::checks::bindings::{unwrapped, value_at};
use crate::domain::checks::calls::call_exempt::{arguments_of, call_on, call_taking, called_name};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{ConstantValue, UnitTypeFacts};
use ward_analysis_engine::domain::check::Visit;

/// The names of methods that compare what they are given. Test libraries are seldom resolved, so
/// the name stands for them.
const COMPARISONS: [&str; 5] = [
    "equals",
    "assertEquals",
    "assertArrayEquals",
    "assertNotEquals",
    "deepEquals",
];

/// Whether the default charset cannot change what the call at `visit` gives, or is what it asks for.
pub(crate) fn harmless_default_charset(visit: &Visit, types: &UnitTypeFacts) -> bool {
    encodes_nothing(visit, types) || compared_with_default_charset(visit, types)
}

/// Whether the call is `"".getBytes()`, on a literal or a constant.
fn encodes_nothing(visit: &Visit, types: &UnitTypeFacts) -> bool {
    called_name(visit.node).is_some_and(|name| name == "getBytes")
        && visit.node.children.first().is_some_and(|receiver| {
            matches!(types.constant(&unwrapped(receiver).span), Some(ConstantValue::Text(text)) if text.is_empty())
        })
}

/// Whether the call at `visit` is one side of a comparison whose other side names the default
/// charset.
fn compared_with_default_charset(visit: &Visit, types: &UnitTypeFacts) -> bool {
    other_sides(visit).into_iter().any(|side| {
        let value = unwrapped(value_at(visit, side));
        arguments_of(value)
            .into_iter()
            .any(|argument| is_default_charset(argument, types))
    })
}

/// What the call is compared with: the other arguments and the receiver of the comparing call, or
/// the arguments of the comparison called on it.
fn other_sides<'a>(visit: &Visit<'a>) -> Vec<&'a SyntaxNode> {
    if let Some(call) = call_taking(visit).filter(|call| compares(call)) {
        let mut sides = arguments_of(call);
        sides.retain(|side| side.span != visit.node.span);
        sides.extend(call.children.first().filter(|c| c.kind == "expression"));
        return sides;
    }
    call_on(visit)
        .filter(|call| compares(call))
        .map(arguments_of)
        .unwrap_or_default()
}

fn compares(call: &SyntaxNode) -> bool {
    called_name(call).is_some_and(|name| COMPARISONS.contains(&name.as_str()))
}

fn is_default_charset(argument: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    types.call_target(&argument.span).is_some_and(|target| {
        target.name == "defaultCharset"
            && target
                .declaring_type
                .as_ref()
                .is_some_and(|owner| owner.name == "java.nio.charset.Charset")
    })
}
