//! The checks of the lints that the type of an expression decides (#1280): casts, `cloned`,
//! `drop` and `forget`, `_` patterns, the clone and `to_string` methods of the standard library,
//! the size of enums and parameters, and the provided methods of a trait. Each reads the notes the
//! compiler's facts hold of a place and reports nothing where a note or a type is missing.
use super::shapes::{cast, every, method_call};
use super::usage::spans_noted;
use super::{EXPRESSIONS, FactCheck};
use crate::domain::trees::{child, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;

/// The sizes of Clippy's defaults: the gap between the two largest variants of an enum
/// (`enum-variant-size-threshold`) and the size of a `Copy` value passed by value
/// (`pass-by-value-size-limit`).
const VARIANT_GAP: u64 = 200;
const BY_VALUE_LIMIT: u64 = 256;

/// The text of the note of the place that starts with `prefix`, without it.
fn note<'a>(types: &'a UnitTypeFacts, span: &Span, prefix: &str) -> Option<&'a str> {
    types.at(span).annotations.iter().find_map(|each| each.strip_prefix(prefix))
}

fn has_note(types: &UnitTypeFacts, span: &Span, wanted: &str) -> bool {
    types.at(span).annotations.iter().any(|each| each == wanted)
}

/// The two numbers of a note such as `ptr_cast_align:1:4`.
fn pair(types: &UnitTypeFacts, span: &Span, prefix: &str) -> Option<(u64, u64)> {
    let (first, second) = note(types, span, prefix)?.split_once(':')?;
    Some((first.parse().ok()?, second.parse().ok()?))
}

/// The width in bits of an integer type; a pointer-sized integer has the width of the host.
fn bits(name: &str) -> Option<u32> {
    let pointer = usize::BITS;
    match name {
        "u8" | "i8" => Some(u8::BITS),
        "u16" | "i16" => Some(u16::BITS),
        "u32" | "i32" => Some(u32::BITS),
        "u64" | "i64" => Some(u64::BITS),
        "u128" | "i128" => Some(u128::BITS),
        "usize" | "isize" => Some(pointer),
        _ => None,
    }
}

fn signed(name: &str) -> bool {
    name.starts_with('i')
}

/// The casts of the nodes under `root` that are not in a constant context, where `From` cannot be
/// called, with the type each is cast to.
fn casts_outside_constants<'a>(root: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>, constant: bool) {
    let constant = constant || makes_constant(root);
    if !constant && cast(root).is_some() {
        found.push(root);
    }
    root.children.iter().enumerate().for_each(|(at, each)| {
        let length = root.kind == "arrayElements" && root.children[..at].iter().any(|before| before.kind == "';'");
        casts_outside_constants(each, found, constant || length);
    });
}

/// Whether what is under `node` is evaluated at compile time: a constant, a static, a `const fn`,
/// a `const` block or the value of an enum discriminant.
fn makes_constant(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "constantItem" | "staticItem" | "constBlockExpression" | "enumItemDiscriminant" => true,
        "function_" => child(node, "functionQualifiers").is_some_and(|qualifiers| qualifiers.children.iter().any(|each| each.kind == "'const'")),
        _ => false,
    }
}

/// Whether `from` converts to `to` through `From` with no loss of a value.
fn lossless(from: &TypeRef, to: &TypeRef) -> bool {
    if !from.arguments.is_empty() || !to.arguments.is_empty() {
        return false;
    }
    let (from, to) = (from.name.as_str(), to.name.as_str());
    match (bits(from), bits(to)) {
        (Some(_), Some(_)) if from.ends_with("size") || to.ends_with("size") => pointer_sized(from, to),
        (Some(small), Some(large)) => small < large && (!signed(from) || signed(to)),
        (Some(_), None) => float_from(from, to),
        (None, Some(_)) => from == "bool",
        (None, None) => (from == "bool" && matches!(to, "f32" | "f64")) || (from == "f32" && to == "f64"),
    }
}

/// The pointer-sized integers have `From` only from the types that fit on every target.
fn pointer_sized(from: &str, to: &str) -> bool {
    match to {
        "usize" => matches!(from, "u8" | "u16"),
        "isize" => matches!(from, "i8" | "i16" | "u8"),
        _ => false,
    }
}

fn float_from(from: &str, to: &str) -> bool {
    match to {
        "f32" => matches!(from, "i8" | "i16" | "u8" | "u16"),
        "f64" => matches!(from, "i8" | "i16" | "i32" | "u8" | "u16" | "u32"),
        _ => false,
    }
}

/// A cast to a wider type that `From` makes with no loss, on an operand that is not a literal.
#[must_use]
pub fn cast_lossless(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        let mut casts = Vec::new();
        casts_outside_constants(root, &mut casts, false);
        casts
            .into_iter()
            .filter(|node| {
                let Some((operand, target)) = cast(node) else { return false };
                let written = text(operand);
                let literal = written.trim_start_matches(['-', '(']).starts_with(|first: char| first.is_ascii_digit());
                let inferred = text(target) == "_";
                let known = types.type_of(&operand.span).zip(types.type_of(&node.span));
                !literal && !inferred && known.is_some_and(|(from, to)| lossless(from, to))
            })
            .map(|node| node.span)
            .collect()
    })
}

/// A cast of a value of a fieldless enum to an integer type that is narrower than its discriminants.
#[must_use]
pub fn cast_enum_truncation(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter(|node| {
                let needed = note(types, &node.span, "enum_cast_bits:").and_then(|n| n.parse::<u32>().ok());
                let target = types.type_of(&node.span).and_then(|ty| bits(&ty.name));
                cast(node).is_some() && needed.zip(target).is_some_and(|(needed, target)| needed > target)
            })
            .map(|node| node.span)
            .collect()
    })
}

/// A cast between raw pointers to a type with a larger alignment than the one it came from, by `as`
/// or by the `cast` method of a pointer.
#[must_use]
pub fn cast_ptr_alignment(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter(|node| (cast(node).is_some() || method_call(node).is_some_and(|call| call.name == "cast" && call.arguments.is_empty())) && pair(types, &node.span, "ptr_cast_align:").is_some_and(|(from, to)| from < to))
            .map(|node| node.span)
            .collect()
    })
}

/// A cast between pointers to slices whose elements have another size, which keeps the length.
#[must_use]
pub fn cast_slice_different_sizes(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter(|node| cast(node).is_some() && pair(types, &node.span, "slice_cast_size:").is_some_and(|(from, to)| from != to && from > 0 && to > 0))
            .map(|node| node.span)
            .collect()
    })
}

/// The segment of the method name of a method call, which is where its lints report.
fn method_name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    method_call(node).and_then(|_| node.children.get(2))
}

fn method_with_note(root: &SyntaxNode, types: &UnitTypeFacts, wanted: &str) -> Vec<Span> {
    every(root, "expression").into_iter().filter(|node| method_call(node).is_some() && has_note(types, &node.span, wanted)).filter_map(|node| method_name(node)).map(|segment| segment.span).collect()
}

/// `.cloned()` where the items or the option hold a reference to a `Copy` type.
#[must_use]
pub fn cloned_instead_of_copied(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| method_with_note(root, types, "cloned_copy"))
}

/// `.flat_map(f)` on an iterator where `f` returns an `Option`.
#[must_use]
pub fn flat_map_option(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| method_with_note(root, types, "flat_map_option"))
}

fn call_with_note(root: &SyntaxNode, types: &UnitTypeFacts, wanted: &str) -> Vec<Span> {
    every(root, "expression").into_iter().filter(|node| has_note(types, &node.span, wanted)).map(|node| node.span).collect()
}

/// The receiver of a method call written `(*value).method()`, where `value` is a reference and the
/// method belongs to a type itself (not to a trait, whose methods may differ between a reference
/// and what it points to): the receiver is dereferenced by the call already.
fn explicit_deref_receiver<'a>(node: &'a SyntaxNode, types: &UnitTypeFacts) -> Option<&'a SyntaxNode> {
    let call = method_call(node)?;
    let target = types.call_target(&node.span)?;
    let own_method = target.declaring_type.is_some() && !target.annotations.iter().any(|each| each == "unresolved" || each.starts_with("trait-fn:"));
    let [open, inner, close] = call.receiver.children.as_slice() else { return None };
    let [star, operand] = inner.children.as_slice() else { return None };
    let written = open.kind == "'('" && close.kind == "')'" && star.kind == "'*'";
    let reference = types.type_of(&operand.span).is_some_and(|ty| matches!(ty.name.as_str(), "&" | "&mut"));
    (own_method && written && reference).then_some(call.receiver)
}

/// `&*value` given where a function takes that very reference type, or where a `let` writes it, and
/// `value` is a smart pointer or a collection; and `(*value).method()` where `value` is a reference.
#[must_use]
pub fn explicit_auto_deref(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        let mut found = call_with_note(root, types, "auto_deref_argument");
        found.extend(every(root, "expression").into_iter().filter_map(|node| explicit_deref_receiver(node, types)).map(|receiver| receiver.span));
        found.extend(spans_noted(root, &["expression"], types, "gate:explicit-auto-deref-receiver"));
        found
    })
}

/// `drop(value)` where `value` has nothing to drop and is not `Copy`.
#[must_use]
pub fn drop_non_drop(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| call_with_note(root, types, "dropped_non_drop:drop"))
}

/// `forget(value)` where `value` has nothing to drop and is not `Copy`.
#[must_use]
pub fn forget_non_drop(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| call_with_note(root, types, "dropped_non_drop:forget"))
}

/// A `_` pattern that matches a value of the unit type, other than a parameter of a function and the
/// pattern of a `let` that writes no type.
#[must_use]
pub fn ignored_unit_patterns(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["wildcardPattern"], |root, types| {
        every(root, "wildcardPattern").into_iter().filter(|node| types.type_of(&node.span).is_some_and(|ty| ty.name == "()")).map(|node| node.span).collect()
    })
}

/// A last `_` arm of a `match` on an enum that stands for one variant only.
#[must_use]
pub fn match_wildcard_for_single_variants(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["wildcardPattern"], |root, types| {
        every(root, "wildcardPattern").into_iter().filter(|node| note(types, &node.span, "single_variant:").is_some()).map(|node| node.span).collect()
    })
}

/// The type with the references around it taken off.
fn without_references(ty: &TypeRef) -> &TypeRef {
    match (ty.name.as_str(), ty.arguments.first()) {
        ("&" | "&mut", Some(inner)) => without_references(inner),
        _ => ty,
    }
}

/// How many references wrap the type.
fn reference_depth(ty: &TypeRef) -> usize {
    match (ty.name.as_str(), ty.arguments.first()) {
        ("&" | "&mut", Some(inner)) => 1 + reference_depth(inner),
        _ => 0,
    }
}

/// `.to_owned()`, `.to_vec()`, `.to_path_buf()` or `.to_os_string()` of the standard library on a
/// struct, an enum, an array or a tuple that is not `Copy`, where the value it gives has the very type of the value it is called on.
#[must_use]
pub fn implicit_clone(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter(|node| {
                let Some(call) = method_call(node).filter(|call| call.arguments.is_empty() && matches!(call.name.as_str(), "to_owned" | "to_vec" | "to_path_buf" | "to_os_string")) else { return false };
                let owned = types.at(&node.span);
                let declared = owned.annotations.iter().any(|each| matches!(each.as_str(), "kind:struct" | "kind:enum" | "implicit-clone:aggregate"));
                let same = types.type_of(&call.receiver.span).map(without_references).zip(owned.ty.as_ref()).is_some_and(|(held, made)| held == made);
                declared && same && has_note(types, &node.span, "std_method")
            })
            .filter_map(|node| method_name(node).map(|segment| segment.span))
            .collect()
    })
}

/// `.to_string()` on a value of two or more references to a `String` or a `Cow<str>`. The standard
/// library has its fast path for these only directly; `str` has it behind any usual number of
/// references too, so it is never reported.
#[must_use]
pub fn inefficient_to_string(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &EXPRESSIONS, |root, types| {
        every(root, "expression")
            .into_iter()
            .filter(|node| {
                let Some(call) = method_call(node).filter(|call| call.name == "to_string" && call.arguments.is_empty()) else { return false };
                let Some(received) = types.type_of(&call.receiver.span) else { return false };
                let held = without_references(received);
                let special = held.name == "String" || (held.name == "Cow" && held.arguments.first().is_some_and(|inner| inner.name == "str"));
                special && reference_depth(received) >= 2 && has_note(types, &node.span, "std_method")
            })
            .filter_map(|node| method_name(node).map(|segment| segment.span))
            .collect()
    })
}

/// An enum whose largest variant is far larger than the next one.
#[must_use]
pub fn large_enum_variant(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["enumeration"], |root, types| {
        every(root, "enumeration")
            .into_iter()
            .filter(|node| pair(types, &node.span, "enum_variant_sizes:").is_some_and(|(largest, second)| largest - second >= VARIANT_GAP))
            .filter_map(|node| child(node, "identifier").map(|name| name.span))
            .collect()
    })
}

/// A parameter of a `Copy` type larger than the limit, passed by value to a function that can be changed.
#[must_use]
pub fn large_types_passed_by_value(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["functionParam"], |root, types| {
        every(root, "functionParam")
            .into_iter()
            .filter(|node| note(types, &node.span, "by_value_size:").and_then(|size| size.parse::<u64>().ok()).is_some_and(|size| size > BY_VALUE_LIMIT))
            .map(|node| node.span)
            .collect()
    })
}

/// An `impl Trait for Type` that leaves out a method the trait provides.
#[must_use]
pub fn missing_trait_methods(message: String) -> Box<dyn RuleCheck> {
    FactCheck::boxed(message, &["typePath"], |root, types| {
        every(root, "traitImpl")
            .into_iter()
            .filter_map(|node| child(node, "typePath"))
            .filter(|path| has_note(types, &path.span, "missing_provided_methods"))
            .map(|path| path.span)
            .collect()
    })
}
