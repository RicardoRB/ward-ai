//! The checks of #1278 that read the unsafe operations of a block, the `NonZero` types and the
//! slices that an `if let` binds.
use super::shapes::{call, every, method_call, unwrapped};
use super::typed::{integer_value, width};
use super::{EXPRESSIONS, FactCheck};
use crate::domain::trees::{child, name, text};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;

/// An `unsafe` block that holds more than one operation that needs `unsafe`.
#[must_use]
pub fn multiple_unsafe_ops_per_block(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["unsafeBlockExpression"], |root, types| {
        every(root, "unsafeBlockExpression")
            .into_iter()
            .filter(|block| {
                let notes = &types.at(&block.span).annotations;
                notes.iter().filter_map(|note| note.strip_prefix("unsafe-ops:")?.parse::<usize>().ok()).any(|count| count > 1)
            })
            .map(|block| block.span)
            .collect()
    })
}

/// The integer type a `NonZero` type holds: `NonZero<u32>`, or `NonZeroU32` when the alias is kept.
fn non_zero_of(ty: &TypeRef) -> Option<(bool, u32)> {
    if ty.name == "NonZero" {
        return width(&ty.arguments.first()?.name);
    }
    width(&ty.name.strip_prefix("NonZero")?.to_ascii_lowercase())
}

/// `u64::from(value.get())` where `value` is a `NonZero` integer of the same signedness and no
/// more bits: the `NonZero` type of the target has a `From` for it, so the value need not leave it.
#[must_use]
pub fn non_zero_suggestions(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter(|node| widened_non_zero(node, types))
            .map(|node| node.span)
            .collect()
    })
}

fn widened_non_zero(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let Some(converted) = call(node) else { return false };
    let [argument] = converted.arguments.as_slice() else { return false };
    let target = text(unwrapped(converted.callee));
    let Some(target) = target.strip_suffix("::from").and_then(width) else { return false };
    let Some(getter) = method_call(unwrapped(argument)).filter(|getter| getter.name == "get" && getter.arguments.is_empty()) else { return false };
    let Some(source) = types.type_of(&getter.receiver.span).and_then(non_zero_of) else { return false };
    source.0 == target.0 && source.1 <= target.1
}

/// The most elements a slice pattern that replaces an index may name.
const LONGEST_PATTERN: u128 = 3;

/// A slice bound by an `if let` pattern that the body only reads at small literal indices.
#[must_use]
pub fn index_refutable_slice(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "ifExpression").into_iter().flat_map(|branch| refutable_bindings(branch, types)).collect()
    })
}

fn refutable_bindings(branch: &SyntaxNode, types: &UnitTypeFacts) -> Vec<ward_analysis_api::domain::ir::Span> {
    let [_, condition, body, ..] = branch.children.as_slice() else { return Vec::new() };
    let [let_token, pattern, _, _] = condition.children.as_slice() else { return Vec::new() };
    if let_token.kind != "'let'" || body.kind != "blockExpression" {
        return Vec::new();
    }
    every(pattern, "identifierPattern")
        .into_iter()
        .filter(|binding| binding.children.len() == 1)
        .filter_map(|binding| child(binding, "identifier").map(|identifier| (binding, name(identifier))))
        .filter(|(_, binding_name)| only_indexed_as_slice(body, binding_name, types))
        .map(|(binding, _)| binding.span)
        .collect()
}

/// Whether every spelling of `binding` in `body` is a use `binding[literal]` of a shared slice
/// reference, with a literal that a pattern of the longest length still names.
fn only_indexed_as_slice(body: &SyntaxNode, binding: &str, types: &UnitTypeFacts) -> bool {
    let spelled = every(body, "identifier").into_iter().filter(|identifier| name(identifier) == binding).count();
    let indexed: Vec<&SyntaxNode> = every(body, "expression").into_iter().filter(|node| indexes(node, binding)).collect();
    let literal_indexes = indexed.iter().filter_map(|node| node.children.get(2).and_then(|index| integer_value(&text(index))));
    let all_small = literal_indexes.clone().count() == indexed.len() && literal_indexes.max().is_some_and(|largest| largest < LONGEST_PATTERN);
    spelled == indexed.len() && all_small && indexed.iter().all(|node| shared_slice(node.children.first(), types))
}

/// `binding[..]`, whatever the index.
fn indexes(node: &SyntaxNode, binding: &str) -> bool {
    let [base, open, _, close] = node.children.as_slice() else { return false };
    open.kind == "'['" && close.kind == "']'" && base.kind == "expression" && text(base) == binding
}

fn shared_slice(base: Option<&SyntaxNode>, types: &UnitTypeFacts) -> bool {
    let Some(ty) = base.and_then(|base| types.type_of(&base.span)) else { return false };
    ty.name == "&" && ty.arguments.first().is_some_and(|held| held.name == "[]")
}

/// An `asm!` block that declares `nomem` and takes a pointer or a reference as an operand.
#[must_use]
pub fn pointers_in_nomem_asm_block(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["macroInvocation", "macroInvocationSemi"], |root, types| {
        ["macroInvocation", "macroInvocationSemi"]
            .into_iter()
            .flat_map(|kind| every(root, kind))
            .filter(|call| types.at(&call.span).annotations.iter().any(|note| note == "asm:nomem-pointer"))
            .map(|call| call.span)
            .collect()
    })
}
