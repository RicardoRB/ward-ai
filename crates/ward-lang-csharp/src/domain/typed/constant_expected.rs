//! `constant-expected-attribute-misuse`: `[ConstantExpected]` on a parameter whose type it does
//! not support or with a `Min` or `Max` that does not fit it or is inverted, and a call that passes
//! a value that cannot be constant (a method call, a local variable, or a parameter that is not
//! itself marked) to a parameter of a method of the project that carries the attribute. A
//! constant out of range, an implementation that drops the attribute and a constant the facts do
//! not know are not decided.

use super::serialized::has_attribute;
use crate::domain::syntax::{child, children, text};
use super::library::{call_parts, core, string_literal, type_of};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeKind, UnitTypeFacts};

/// The radix of hexadecimal digits.
const HEX_RADIX: u32 = 16;

pub(super) const KINDS: &[&str] = &["parameter", "type_", "primary_expression", "argument_value"];
const MARKER: &str = "ConstantExpected";

/// How a parameter type takes the bounds.
enum Class {
    Integer(i128, i128),
    Char,
    Float,
    Other,
    Unsupported,
}

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, types, &mut found);
    found
}

fn visit(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if node.kind == "parameter" {
        found.extend(marker(node).filter(|attribute| misused(node, attribute, types)).map(|attribute| attribute.span));
    }
    if matches!(node.kind.as_str(), "method_declaration" | "local_function_declaration") {
        found.extend(non_constant_arguments(node, types));
    }
    node.children.iter().for_each(|c| visit(c, types, found));
}

/// The `ConstantExpected` attribute of a parameter.
fn marker(parameter: &SyntaxNode) -> Option<&SyntaxNode> {
    let sections = children(child(parameter, "attributes")?, "attribute_section");
    sections.filter_map(|s| child(s, "attribute_list")).flat_map(|list| children(list, "attribute")).find(|a| child(a, "attribute_name").is_some_and(|n| names_marker(&text(n))))
}

fn names_marker(written: &str) -> bool {
    let last = written.rsplit('.').next().unwrap_or(written);
    last.strip_suffix("Attribute").unwrap_or(last) == MARKER
}

fn misused(parameter: &SyntaxNode, attribute: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let class = classify(parameter, types);
    match class {
        Class::Unsupported => true,
        Class::Other => false,
        _ => bounds_misused(&class, attribute),
    }
}

fn classify(parameter: &SyntaxNode, types: &UnitTypeFacts) -> Class {
    let Some(ty) = types.type_of(&parameter.span) else { return Class::Other };
    if ty.array_depth > 0 {
        return Class::Unsupported;
    }
    match ty.name.as_str() {
        "System.SByte" => Class::Integer(i128::from(i8::MIN), i128::from(i8::MAX)),
        "System.Byte" => Class::Integer(0, i128::from(u8::MAX)),
        "System.Int16" => Class::Integer(i128::from(i16::MIN), i128::from(i16::MAX)),
        "System.UInt16" => Class::Integer(0, i128::from(u16::MAX)),
        "System.Int32" => Class::Integer(i128::from(i32::MIN), i128::from(i32::MAX)),
        "System.UInt32" => Class::Integer(0, i128::from(u32::MAX)),
        "System.Int64" => Class::Integer(i128::from(i64::MIN), i128::from(i64::MAX)),
        "System.UInt64" => Class::Integer(0, i128::from(u64::MAX)),
        "System.Char" => Class::Char,
        "System.Single" | "System.Double" => Class::Float,
        "System.Decimal" => Class::Unsupported,
        "System.Boolean" | "System.String" | "System.IntPtr" | "System.UIntPtr" => Class::Other,
        _ if is_enum(parameter, types) => Class::Other,
        _ => Class::Unsupported,
    }
}

fn is_enum(parameter: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    child(parameter, "type_").and_then(|written| types.shape_of(&written.span)).is_none_or(|shape| shape.kind == TypeKind::Enum)
}

/// A value an attribute bound is written as.
#[derive(Debug, PartialEq)]
enum Bound {
    Integer(i128),
    Char,
    Text,
    Flag,
    Fraction,
}

/// Whether a `Min` or `Max` of the attribute does not fit the parameter, or the two are inverted.
fn bounds_misused(class: &Class, attribute: &SyntaxNode) -> bool {
    let (min, max) = (named(attribute, "Min"), named(attribute, "Max"));
    let inverted = matches!((&min, &max), (Some(Bound::Integer(low)), Some(Bound::Integer(high))) if low > high);
    inverted || [min, max].iter().flatten().any(|bound| !fits(class, bound))
}

fn fits(class: &Class, bound: &Bound) -> bool {
    match (class, bound) {
        (Class::Integer(low, high), Bound::Integer(value)) => (low..=high).contains(&value),
        (Class::Integer(..) | Class::Char, Bound::Text | Bound::Flag | Bound::Fraction)
        | (Class::Float, Bound::Text | Bound::Flag) => false,
        _ => true,
    }
}

/// The bound a named argument `name = value` of the attribute gives, when it is a plain literal.
fn named(attribute: &SyntaxNode, name: &str) -> Option<Bound> {
    let arguments = child(attribute, "attribute_arguments")?;
    let argument = children(arguments, "attribute_argument").find(|a| child(a, "identifier").is_some_and(|i| text(i) == name))?;
    bound(argument.children.last()?)
}

fn bound(value: &SyntaxNode) -> Option<Bound> {
    let inner = core(value);
    if string_literal(inner).is_some() {
        return Some(Bound::Text);
    }
    let written = text(inner);
    if written.starts_with('\'') {
        return Some(Bound::Char);
    }
    if matches!(written.as_str(), "true" | "false") {
        return Some(Bound::Flag);
    }
    limit(&written).or_else(|| number(&written))
}

/// `int.MinValue`, `System.Byte.MaxValue` and the like.
fn limit(written: &str) -> Option<Bound> {
    let (ty, which) = written.rsplit_once('.')?;
    let ty = ty.strip_prefix("System.").unwrap_or(ty);
    let (low, high): (i128, i128) = match ty {
        "sbyte" | "SByte" => (i128::from(i8::MIN), i128::from(i8::MAX)),
        "byte" | "Byte" => (0, i128::from(u8::MAX)),
        "short" | "Int16" => (i128::from(i16::MIN), i128::from(i16::MAX)),
        "ushort" | "UInt16" => (0, i128::from(u16::MAX)),
        "int" | "Int32" => (i128::from(i32::MIN), i128::from(i32::MAX)),
        "uint" | "UInt32" => (0, i128::from(u32::MAX)),
        "long" | "Int64" => (i128::from(i64::MIN), i128::from(i64::MAX)),
        "ulong" | "UInt64" => (0, i128::from(u64::MAX)),
        _ => return None,
    };
    match which {
        "MinValue" => Some(Bound::Integer(low)),
        "MaxValue" => Some(Bound::Integer(high)),
        _ => None,
    }
}

fn number(written: &str) -> Option<Bound> {
    let (negative, digits) = written.strip_prefix('-').map_or((false, written), |rest| (true, rest));
    let plain = digits.replace('_', "");
    if plain.contains(['.', 'e', 'E']) && !plain.starts_with("0x") || plain.ends_with(['f', 'F', 'd', 'D', 'm', 'M']) && !plain.starts_with("0x") {
        return plain.chars().next().is_some_and(|c| c.is_ascii_digit()).then_some(Bound::Fraction);
    }
    let digits = plain.trim_end_matches(['u', 'U', 'l', 'L']);
    let value = match digits.strip_prefix("0x") {
        Some(hex) => i128::from_str_radix(hex, HEX_RADIX).ok()?,
        None => digits.parse::<i128>().ok()?,
    };
    Some(Bound::Integer(if negative { -value } else { value }))
}

/// The calls in a method that pass a value that cannot be constant to a `[ConstantExpected]` parameter.
fn non_constant_arguments(method: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut not_constant = Vec::new();
    for parameter in descendants_of(method, "parameter") {
        if marker(parameter).is_none() {
            not_constant.extend(parameter_name(parameter));
        }
    }
    for declarator in descendants_of(method, "local_variable_declarator") {
        not_constant.extend(child(declarator, "identifier").map(text));
    }
    let mut found = Vec::new();
    calls(method, &mut |call, args| {
        let Some(target) = types.call_target(&call.span).filter(|t| t.parameter_annotations.iter().any(|a| has_attribute(a, MARKER))) else { return };
        for (at, arg) in args.iter().enumerate() {
            if target.parameter_annotations.get(at).is_some_and(|a| has_attribute(a, MARKER)) && varies(arg, &not_constant, types) {
                found.push(arg.span);
            }
        }
    });
    found
}

fn parameter_name(parameter: &SyntaxNode) -> Option<String> {
    child(parameter, "identifier").map(text)
}

fn descendants_of<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    let mut found = Vec::new();
    collect(node, kind, &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, kind: &str, found: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        found.push(node);
    }
    node.children.iter().for_each(|c| collect(c, kind, found));
}

fn calls<'a>(node: &'a SyntaxNode, visit: &mut impl FnMut(&'a SyntaxNode, Vec<&'a SyntaxNode>)) {
    if let Some((_, args)) = call_parts(node) {
        visit(node, args);
    }
    node.children.iter().for_each(|c| calls(c, visit));
}

/// Whether the argument is a call, or a name of a variable of the method that is not constant, and has no constant fact.
fn varies(arg: &SyntaxNode, variables: &[String], types: &UnitTypeFacts) -> bool {
    if types.constant(&arg.span).is_some() || type_of(types, arg).is_none() {
        return false;
    }
    let inner = core(arg);
    match inner.kind.as_str() {
        "simple_name" => variables.contains(&text(inner)),
        _ => call_parts(inner).is_some_and(|(callee, _)| text(callee) != "nameof"),
    }
}
