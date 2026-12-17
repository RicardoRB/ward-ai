//! The checks of #1278 that read the unsafe operations of a block, the `NonZero` types and the
//! slices that an `if let` binds.
use super::shapes::{call, cast, every, method_call, unwrapped};
use super::typed::{integer_value, width};
use super::{EXPRESSIONS, FactCheck};
use crate::domain::trees::{child, name, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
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

/// `u64::from(value.get())` or `value.get() as u64` where `value` is a `NonZero` integer of the same
/// signedness and no more bits: the `NonZero` type of the target has a `From` for it, so the value
/// need not leave it.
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
    if let Some((operand, target)) = cast(node) {
        return width(&text(target)).is_some_and(|target| widens(operand, target, types));
    }
    let Some(converted) = call(node) else { return false };
    let [argument] = converted.arguments.as_slice() else { return false };
    let target = text(unwrapped(converted.callee));
    target.strip_suffix("::from").and_then(width).is_some_and(|target| widens(argument, target, types))
}

/// Whether `value` is the `get()` of a `NonZero` integer of the same signedness as `target` and no
/// more bits.
fn widens(value: &SyntaxNode, target: (bool, u32), types: &UnitTypeFacts) -> bool {
    let Some(getter) = method_call(unwrapped(value)).filter(|getter| getter.name == "get" && getter.arguments.is_empty()) else { return false };
    let Some(source) = types.type_of(&getter.receiver.span).and_then(non_zero_of) else { return false };
    source.0 == target.0 && source.1 <= target.1
}

/// The most elements a slice pattern that replaces an index may name.
const LONGEST_PATTERN: u128 = 3;

/// A slice bound by the pattern of an `if let` (or one of its chain), a `while let` or a `match` arm
/// that the places the binding lives in only read at small literal indices.
#[must_use]
pub fn index_refutable_slice(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        let mut found = Vec::new();
        for kind in ["ifExpression", "predicateLoopExpression"] {
            every(root, kind).into_iter().for_each(|branch| found.extend(condition_bindings(branch, types)));
        }
        every(root, "matchArms").into_iter().for_each(|arms| found.extend(arm_bindings(arms, types)));
        found
    })
}

/// The bindings of the `let` conditions of an `if` or a `while`, whose scope is what follows the
/// `let` in the condition and the block.
fn condition_bindings(branch: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let [_, condition, body, ..] = branch.children.as_slice() else { return Vec::new() };
    if body.kind != "blockExpression" {
        return Vec::new();
    }
    let lets = every(condition, "expression").into_iter().filter(|each| each.children.first().is_some_and(|first| first.kind == "'let'"));
    lets.filter_map(|each| Some((each, each.children.get(1)?)))
        .flat_map(|(each, pattern)| slice_bindings(pattern, each.span.end_offset(), &[condition, body], types))
        .collect()
}

/// The bindings of each arm of a `match`, whose scope is the guard and the value of the arm.
fn arm_bindings(arms: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let starts: Vec<usize> = arms.children.iter().enumerate().filter(|(_, each)| each.kind == "matchArm").map(|(at, _)| at).collect();
    let mut found = Vec::new();
    for (position, start) in starts.iter().enumerate() {
        let end = starts.get(position + 1).copied().unwrap_or(arms.children.len());
        let scope: Vec<&SyntaxNode> = arms.children[*start..end].iter().collect();
        if let Some(pattern) = child(&arms.children[*start], "pattern") {
            found.extend(slice_bindings(pattern, pattern.span.end_offset(), &scope, types));
        }
    }
    found
}

/// The plain bindings of `pattern`, each of a name the pattern binds once, that `scopes` only index.
fn slice_bindings(pattern: &SyntaxNode, after: usize, scopes: &[&SyntaxNode], types: &UnitTypeFacts) -> Vec<Span> {
    let bindings: Vec<(&SyntaxNode, String)> = every(pattern, "identifierPattern")
        .into_iter()
        .filter(|binding| binding.children.len() == 1)
        .filter_map(|binding| child(binding, "identifier").map(|identifier| (binding, name(identifier))))
        .collect();
    bindings
        .iter()
        .filter(|(_, binding_name)| bindings.iter().filter(|(_, other)| other == binding_name).count() == 1)
        .filter(|(_, binding_name)| only_indexed_as_slice(scopes, after, binding_name, types))
        .map(|(binding, _)| binding.span)
        .collect()
}

/// Whether every spelling of `binding` from `after` on in `scopes` is a use `binding[literal]` of a
/// shared slice reference, with a literal that a pattern of the longest length still names.
fn only_indexed_as_slice(scopes: &[&SyntaxNode], after: usize, binding: &str, types: &UnitTypeFacts) -> bool {
    let spelled = scopes.iter().flat_map(|scope| every(scope, "identifier")).filter(|identifier| identifier.span.start_offset() >= after && name(identifier) == binding).count();
    let indexed: Vec<&SyntaxNode> = scopes.iter().flat_map(|scope| every(scope, "expression")).filter(|node| node.span.start_offset() >= after && indexes(node, binding)).collect();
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
