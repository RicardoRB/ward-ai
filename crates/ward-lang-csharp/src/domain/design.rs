//! Design rules of the .NET analyzers that the syntax tree decides: enumerations, equality
//! operators, static holders, static constructors, attribute classes, indexers and event-like
//! names. Each function lists the spans to report; only the declarations visible outside the
//! assembly are read, as the analyzers do by default.

use crate::domain::declared::{Declared, Member, declared_types, members};
use crate::domain::syntax::{child, children, name, name_text, text, tokens};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("enum-without-zero-value", enum_without_zero_value),
    ("enum-flags-attribute-missing", enum_flags_attribute_missing),
    ("enum-flags-attribute-unjustified", enum_flags_attribute_unjustified),
    ("enum-member-prefixed-with-type-name", enum_member_prefixed_with_type_name),
    ("equality-operator-on-reference-type", equality_operator_on_reference_type),
    ("equality-operator-missing-on-value-type", equality_operator_missing_on_value_type),
    ("static-holder-type-not-static", static_holder_type_not_static),
    ("static-field-initialized-in-static-constructor", static_field_initialized_in_static_constructor),
    ("attribute-argument-without-accessor", attribute_argument_without_accessor),
    ("indexer-argument-type", indexer_argument_type),
    ("method-should-be-event", method_should_be_event),
];

/// The widest shift of a constant that is evaluated: the width of the widest integer a constant holds.
const MAX_SHIFT: u32 = 64;

/// The radix of hexadecimal digits.
const HEX_RADIX: u32 = 16;

const FLAGS: &[&str] = &["Flags", "FlagsAttribute", "System.Flags", "System.FlagsAttribute"];

/// An enumeration whose member values could all be computed.
struct Enumeration<'a> {
    declared: Declared<'a>,
    flags: bool,
    members: Vec<(&'a SyntaxNode, i128)>,
}

fn enumerations(root: &SyntaxNode) -> Vec<Enumeration<'_>> {
    declared_types(root)
        .into_iter()
        .filter(|d| d.decl.kind == "enum_declaration" && d.visible)
        .filter_map(|declared| {
            let flags = declared.has_attribute(FLAGS);
            let members = values(declared.decl)?;
            Some(Enumeration { declared, flags, members })
        })
        .collect()
}

/// The identifier and the value of each member; `None` when a value is not a constant this reader
/// can compute (a cast, a member of another type, a call).
fn values(decl: &SyntaxNode) -> Option<Vec<(&SyntaxNode, i128)>> {
    let body = child(decl, "enum_body")?;
    let mut known = BTreeMap::new();
    let mut out = Vec::new();
    let mut next: i128 = 0;
    for member in children(body, "enum_member_declaration") {
        let identifier = name(member)?;
        let value = match child(member, "constant_expression") {
            Some(expression) => evaluate(&text(expression), &known)?,
            None => next,
        };
        known.insert(text(identifier), value);
        next = value.checked_add(1)?;
        out.push((identifier, value));
    }
    Some(out)
}

/// A constant expression of integers, enumeration members, `|`, `&`, `^`, `<<`, `>>`, `~`, `-` and
/// parentheses.
fn evaluate(source: &str, known: &BTreeMap<String, i128>) -> Option<i128> {
    let mut calc = Calc { chars: source.chars().collect(), at: 0, known };
    let value = calc.bit_or()?;
    (calc.at == calc.chars.len()).then_some(value)
}

struct Calc<'a> {
    chars: Vec<char>,
    at: usize,
    known: &'a BTreeMap<String, i128>,
}

impl Calc<'_> {
    fn eat(&mut self, symbol: &str) -> bool {
        let wanted: Vec<char> = symbol.chars().collect();
        let found = self.chars[self.at..].starts_with(&wanted);
        if found {
            self.at += wanted.len();
        }
        found
    }

    fn bit_or(&mut self) -> Option<i128> {
        let mut value = self.bit_xor()?;
        while self.eat("|") {
            value |= self.bit_xor()?;
        }
        Some(value)
    }

    fn bit_xor(&mut self) -> Option<i128> {
        let mut value = self.bit_and()?;
        while self.eat("^") {
            value ^= self.bit_and()?;
        }
        Some(value)
    }

    fn bit_and(&mut self) -> Option<i128> {
        let mut value = self.shift()?;
        while self.eat("&") {
            value &= self.shift()?;
        }
        Some(value)
    }

    fn shift(&mut self) -> Option<i128> {
        let mut value = self.unary()?;
        loop {
            let left = self.eat("<<");
            if !left && !self.eat(">>") {
                return Some(value);
            }
            let by = u32::try_from(self.unary()?).ok().filter(|by| *by < MAX_SHIFT)?;
            value = if left { value.checked_shl(by)? } else { value >> by };
        }
    }

    fn unary(&mut self) -> Option<i128> {
        if self.eat("-") {
            return self.unary()?.checked_neg();
        }
        if self.eat("~") {
            return Some(!self.unary()?);
        }
        if self.eat("(") {
            let value = self.bit_or()?;
            return self.eat(")").then_some(value);
        }
        self.atom()
    }

    fn atom(&mut self) -> Option<i128> {
        let start = self.at;
        while self.chars.get(self.at).is_some_and(|c| c.is_alphanumeric() || *c == '_') {
            self.at += 1;
        }
        let word: String = self.chars[start..self.at].iter().collect();
        if word.chars().next()?.is_ascii_digit() {
            return number(&word);
        }
        self.known.get(&word).copied()
    }
}

fn number(word: &str) -> Option<i128> {
    let digits: String = word.chars().filter(|c| *c != '_').collect();
    let lower = digits.to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix("0x") {
        return i128::from_str_radix(hex.trim_end_matches(['u', 'l']), HEX_RADIX).ok();
    }
    if let Some(binary) = lower.strip_prefix("0b") {
        return i128::from_str_radix(binary.trim_end_matches(['u', 'l']), 2).ok();
    }
    lower.trim_end_matches(['u', 'l']).parse().ok()
}

fn is_single_bit(value: i128) -> bool {
    value > 0 && value & (value - 1) == 0
}

/// Whether `value` is the union of the other members whose bits it holds.
fn is_combination(value: i128, all: &[i128]) -> bool {
    let union = all.iter().filter(|m| **m != 0 && **m != value && **m & value == **m).fold(0, |a, m| a | m);
    union == value
}

fn is_contiguous(all: &[i128]) -> bool {
    let mut sorted = all.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    sorted.windows(2).all(|w| w[1] - w[0] == 1)
}

/// CA1008: an enumeration without the attribute has no zero member, or one with the attribute names
/// its zero member anything but `None` or has several.
#[must_use]
pub fn enum_without_zero_value(root: &SyntaxNode) -> Vec<Span> {
    enumerations(root)
        .into_iter()
        .filter(|e| !e.members.is_empty())
        .filter(|e| {
            let zeros: Vec<_> = e.members.iter().filter(|(_, v)| *v == 0).collect();
            if e.flags {
                zeros.len() > 1 || zeros.iter().any(|(id, _)| text(id) != "None")
            } else {
                zeros.is_empty()
            }
        })
        .filter_map(|e| name(e.declared.decl).map(|n| n.span))
        .collect()
}

fn values_of(e: &Enumeration<'_>) -> Vec<i128> {
    e.members.iter().map(|(_, v)| *v).collect()
}

/// Consecutive values that make a run read as a numbered sequence.
const MIN_NUMBERED_RUN: usize = 3;

/// Whether the values read as a numbered sequence that happens to hold sums of bits: some run of at
/// least three consecutive non-zero values holds two or more combinations (`1, 2, 3, 4, 5` holds `3`
/// and `5`), where a flags enumeration with the one combination `A | B` (`1, 2, 3, 4`) does not.
fn is_numbered_sequence(all: &[i128]) -> bool {
    let mut sorted: Vec<i128> = all.iter().copied().filter(|v| *v != 0).collect();
    sorted.sort_unstable();
    sorted.dedup();
    sorted
        .chunk_by(|a, b| b - a == 1)
        .any(|run| run.len() >= MIN_NUMBERED_RUN && run.iter().filter(|v| !is_single_bit(**v)).count() >= 2)
}

/// CA1027: the values are single bits or combinations of other members, do not read as a numbered
/// sequence, and the enumeration has no `Flags` attribute.
#[must_use]
pub fn enum_flags_attribute_missing(root: &SyntaxNode) -> Vec<Span> {
    enumerations(root)
        .into_iter()
        .filter(|e| !e.flags)
        .filter(|e| {
            let all = values_of(e);
            let nonzero: Vec<i128> = all.iter().copied().filter(|v| *v != 0).collect();
            nonzero.len() >= 2
                && all.iter().all(|v| *v >= 0)
                && nonzero.iter().any(|v| is_single_bit(*v) && *v > 1)
                && nonzero.iter().all(|v| is_single_bit(*v) || is_combination(*v, &all))
                && !is_contiguous(&all)
                && !is_numbered_sequence(&all)
        })
        .filter_map(|e| name(e.declared.decl).map(|n| n.span))
        .collect()
}

/// CA2217: the enumeration has the `Flags` attribute and a value that is neither a single bit nor a
/// combination of other members.
#[must_use]
pub fn enum_flags_attribute_unjustified(root: &SyntaxNode) -> Vec<Span> {
    enumerations(root)
        .into_iter()
        .filter(|e| e.flags)
        .filter(|e| {
            let all = values_of(e);
            all.iter().all(|v| *v >= 0)
                && all.iter().any(|v| *v != 0 && !is_single_bit(*v) && !is_combination(*v, &all))
        })
        .filter_map(|e| name(e.declared.decl).map(|n| n.span))
        .collect()
}

/// CA1712: a member of the enumeration starts with the name of the enumeration.
#[must_use]
pub fn enum_member_prefixed_with_type_name(root: &SyntaxNode) -> Vec<Span> {
    declared_types(root)
        .into_iter()
        .filter(|d| d.decl.kind == "enum_declaration" && d.visible)
        .flat_map(|d| {
            let prefix = d.name().to_lowercase();
            let body = child(d.decl, "enum_body");
            body.into_iter()
                .flat_map(|b| children(b, "enum_member_declaration"))
                .filter_map(name)
                .filter(|id| !prefix.is_empty() && text(id).to_lowercase().starts_with(&prefix))
                .map(|id| id.span)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn operator_symbol(member: &Member<'_>) -> Option<String> {
    (member.body.kind == "operator_declaration")
        .then(|| child(member.body, "overloadable_operator").map(text))
        .flatten()
}

fn all_members<'a>(root: &'a SyntaxNode, kind: &str) -> Vec<(Declared<'a>, Vec<Member<'a>>)> {
    declared_types(root)
        .into_iter()
        .filter(|d| d.decl.kind == kind && d.visible)
        .map(|d| {
            let found = members(&d);
            (d, found)
        })
        .collect()
}

/// CA1046: a visible class overloads `==`.
#[must_use]
pub fn equality_operator_on_reference_type(root: &SyntaxNode) -> Vec<Span> {
    all_members(root, "class_declaration")
        .into_iter()
        .flat_map(|(_, found)| found)
        .filter(|m| operator_symbol(m).is_some_and(|s| s == "=="))
        .map(|m| m.body.span)
        .collect()
}

fn overrides_equals(member: &Member<'_>) -> bool {
    member.body.kind == "method_declaration"
        && member.has("override")
        && child(member.body, "member_name").is_some_and(|n| text(n) == "Equals")
        && child(member.body, "parameter_list")
            .is_some_and(|p| children(p, "parameter").count() == 1 && is_object(&parameter_type(p)))
}

fn parameter_type(list: &SyntaxNode) -> String {
    children(list, "parameter").next().and_then(|p| child(p, "type_")).map(text).unwrap_or_default()
}

fn is_object(type_text: &str) -> bool {
    matches!(type_text.trim_end_matches('?'), "object" | "Object" | "System.Object")
}

/// CA2231: a visible struct overrides `Equals(object)` and declares no `==`.
#[must_use]
pub fn equality_operator_missing_on_value_type(root: &SyntaxNode) -> Vec<Span> {
    all_members(root, "struct_declaration")
        .into_iter()
        .filter(|(d, found)| {
            !d.has("partial")
                && found.iter().any(overrides_equals)
                && !found.iter().any(|m| operator_symbol(m).is_some_and(|s| s == "=="))
        })
        .filter_map(|(d, _)| name(d.decl).map(|n| n.span))
        .collect()
}

/// A member that a static class could hold: static, or a constant.
fn is_static_member(member: &Member<'_>) -> bool {
    match member.body.kind.as_str() {
        "constant_declaration" => true,
        "field_declaration" | "method_declaration" | "property_declaration" | "event_declaration" | "constructor_declaration" | "type_declaration_body" => member.has("static"),
        _ => false,
    }
}

/// CA1052: a visible class has only static members, no base class and no `static` modifier.
#[must_use]
pub fn static_holder_type_not_static(root: &SyntaxNode) -> Vec<Span> {
    all_members(root, "class_declaration")
        .into_iter()
        .filter(|(d, found)| {
            !d.has("static")
                && !d.has("abstract")
                && !d.has("partial")
                && child(d.decl, "class_base").is_none()
                && found.iter().any(|m| m.body.kind != "constructor_declaration")
                && found.iter().all(is_static_member)
        })
        .filter_map(|(d, _)| name(d.decl).map(|n| n.span))
        .collect()
}

/// The names of the static fields a type declares.
fn static_fields(found: &[Member<'_>]) -> Vec<String> {
    found
        .iter()
        .filter(|m| m.body.kind == "field_declaration" && m.has("static"))
        .flat_map(|m| {
            child(m.body, "variable_declarators")
                .into_iter()
                .flat_map(|list| children(list, "variable_declarator").map(name_text))
        })
        .collect()
}

/// Whether every statement of `block` assigns a static field of the type with `=`.
fn only_field_assignments(block: &SyntaxNode, fields: &[String], owner: &str) -> bool {
    let Some(list) = child(block, "statement_list") else {
        return false;
    };
    !list.children.is_empty()
        && list.children.iter().all(|statement| {
            let toks = tokens(statement);
            let target = match toks.as_slice() {
                [field, eq, .., semi] if eq == "=" && semi == ";" => Some(field),
                [class, dot, field, eq, .., semi] if dot == "." && class == owner && eq == "=" && semi == ";" => Some(field),
                _ => None,
            };
            let single = toks.iter().filter(|t| t.as_str() == ";").count() == 1;
            single && target.is_some_and(|t| fields.contains(t))
        })
}

/// CA1810 and CA2207: the static constructor of a class or a struct only assigns its static fields.
#[must_use]
pub fn static_field_initialized_in_static_constructor(root: &SyntaxNode) -> Vec<Span> {
    declared_types(root)
        .into_iter()
        .filter(|d| matches!(d.decl.kind.as_str(), "class_declaration" | "struct_declaration"))
        .flat_map(|d| {
            let found = members(&d);
            let fields = static_fields(&found);
            let owner = d.name();
            found
                .iter()
                .filter(|m| m.body.kind == "constructor_declaration" && m.has("static"))
                .filter(|m| {
                    child(m.body, "method_body")
                        .and_then(|b| child(b, "block"))
                        .is_some_and(|block| only_field_assignments(block, &fields, &owner))
                })
                .map(|m| m.holder.span)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The name of the property a constructor parameter should have.
fn is_attribute_base(declared: &Declared<'_>) -> bool {
    child(declared.decl, "class_base").is_some_and(|base| {
        let types: Vec<&SyntaxNode> = children(base, "base_type").collect();
        types.len() == 1 && matches!(text(types[0]).as_str(), "Attribute" | "System.Attribute")
    })
}

fn has_getter(property: &SyntaxNode) -> bool {
    child(property, "property_body").is_some_and(|b| {
        b.children.iter().any(|c| c.kind == "expression")
            || children(b, "accessor_declaration").any(|a| child(a, "accessor_keyword").is_some_and(|k| text(k) == "get"))
    })
}

/// CA1019: a constructor of a visible attribute class has a parameter without a readable property of
/// the same name in another case.
#[must_use]
pub fn attribute_argument_without_accessor(root: &SyntaxNode) -> Vec<Span> {
    all_members(root, "class_declaration")
        .into_iter()
        .filter(|(d, _)| is_attribute_base(d) && !d.has("partial") && !d.has("abstract"))
        .flat_map(|(_, found)| {
            let properties: Vec<String> = found
                .iter()
                .filter(|m| m.body.kind == "property_declaration" && has_getter(m.body))
                .filter_map(|m| child(m.body, "member_name").map(|n| text(n).to_lowercase()))
                .collect();
            found
                .iter()
                .filter(|m| m.body.kind == "constructor_declaration" && m.visible && !m.has("static"))
                .flat_map(|m| child(m.body, "parameter_list").into_iter().flat_map(|l| children(l, "parameter")))
                .filter_map(name)
                .filter(|p| !properties.contains(&text(p).to_lowercase()))
                .map(|p| p.span)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn is_index_type(type_text: &str) -> bool {
    matches!(
        type_text.trim_end_matches('?'),
        "int" | "long" | "object" | "string" | "Int32" | "Int64" | "Object" | "String" | "System.Int32" | "System.Int64"
            | "System.Object" | "System.String"
    )
}

/// CA1043: a visible indexer takes an index that is not an integer, a string or an object.
#[must_use]
pub fn indexer_argument_type(root: &SyntaxNode) -> Vec<Span> {
    declared_types(root)
        .into_iter()
        .filter(|d| d.visible && !d.has_base_list() && matches!(d.decl.kind.as_str(), "class_declaration" | "struct_declaration" | "interface_declaration"))
        .flat_map(|d| members(&d))
        .filter(|m| m.visible && !m.has("override") && m.body.kind == "indexer_declaration")
        .filter(|m| {
            child(m.body, "parameter_list").is_some_and(|l| {
                children(l, "parameter").any(|p| child(p, "type_").is_some_and(|t| !is_index_type(&text(t))))
            })
        })
        .map(|m| m.body.span)
        .collect()
}

const EVENT_PREFIXES: [&str; 4] = ["AddOn", "RemoveOn", "Fire", "Raise"];

/// CA1030: a visible method is named like an event raiser: `AddOn`, `RemoveOn`, `Fire` or `Raise`
/// followed by the rest of the name.
#[must_use]
pub fn method_should_be_event(root: &SyntaxNode) -> Vec<Span> {
    declared_types(root)
        .into_iter()
        .filter(|d| d.visible && !d.has_base_list() && matches!(d.decl.kind.as_str(), "class_declaration" | "struct_declaration" | "interface_declaration"))
        .flat_map(|d| members(&d))
        .filter(|m| m.visible && !m.has("override") && m.body.kind == "method_declaration")
        .filter_map(|m| child(m.body, "member_name"))
        .filter(|n| {
            let id = text(n);
            EVENT_PREFIXES.iter().any(|p| {
                id.strip_prefix(p).is_some_and(|rest| rest.chars().next().is_none_or(|c| !c.is_lowercase()))
            })
        })
        .map(|n| n.span)
        .collect()
}
