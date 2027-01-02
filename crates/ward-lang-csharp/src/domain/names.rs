//! Naming rules of the .NET analyzers that read an identifier: a type name inside a member or
//! parameter name (CA1720) and a string that holds a URI (CA1054, CA1055, CA1056). The tokens of a
//! name are split at the case changes and at underscores.

use crate::domain::declared::{Member, declared_types, members};
use crate::domain::syntax::{child, children, name, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use crate::domain::syntax::TreeScan;

/// The scans of this module, by rule name.
pub(super) const SCANS: &[(&str, TreeScan)] = &[
    ("identifier-contains-type-name", identifier_contains_type_name),
    ("uri-typed-as-string", uri_typed_as_string),
];

/// The words of an identifier: `parseIntValue` gives `parse`, `Int`, `Value`; `URLPath` gives `URL`,
/// `Path`.
fn words(identifier: &str) -> Vec<String> {
    let chars: Vec<char> = identifier.trim_start_matches('@').chars().collect();
    let mut out = Vec::new();
    let mut word = String::new();
    for (i, c) in chars.iter().enumerate() {
        let boundary = *c == '_'
            || (c.is_uppercase()
                && i > 0
                && (chars[i - 1].is_lowercase()
                    || chars[i - 1].is_ascii_digit()
                    || (chars[i - 1].is_uppercase() && chars.get(i + 1).is_some_and(|n| n.is_lowercase()))));
        if boundary && !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
        if *c != '_' {
            word.push(*c);
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

const LANGUAGE_TYPES: &[&str] = &[
    "bool", "wchar", "int8", "uint8", "short", "ushort", "int", "uint", "integer", "uinteger", "long", "ulong", "unsigned",
    "signed", "float", "float32", "float64",
];

const INDEPENDENT_TYPES: &[&str] = &[
    "object", "boolean", "char", "string", "sbyte", "byte", "ubyte", "int16", "uint16", "int32", "uint32", "int64", "uint64",
    "intptr", "ptr", "pointer", "uinptr", "uptr", "upointer", "single", "double", "decimal", "guid",
];

/// Type names that are also ordinary English words (`Long`, `Short`, `Signed`, `Single`, `Double`):
/// they name a type only as the whole identifier, as the last word after a conversion or accessor verb (`ToLong`) or
/// before the noun of a value (`longValue`), and not inside a phrase such as `HowLongItLasts`.
const ENGLISH_TYPES: &[&str] = &["short", "long", "signed", "unsigned", "single", "double", "char"];

const TYPE_VERBS: &[&str] = &["to", "get", "set", "as", "read", "write", "parse", "from", "convert", "try", "cast", "box", "unbox"];

const VALUE_NOUNS: &[&str] = &["value", "values", "array", "number", "count", "key", "id", "index", "size", "list", "data", "var", "type"];

fn names_a_type(identifier: &str, parameter: bool) -> bool {
    let lower: Vec<String> = words(identifier).iter().map(|w| w.to_lowercase()).collect();
    lower.iter().enumerate().any(|(i, w)| {
        let word = w.as_str();
        let known = LANGUAGE_TYPES.contains(&word) || (parameter && INDEPENDENT_TYPES.contains(&word));
        known && (!ENGLISH_TYPES.contains(&word) || stands_for_type(&lower, i))
    })
}

/// Whether the English word at `index` is the data type: alone, after the `U` of an unsigned type
/// (`UShort`), last after a verb that converts to it, or before a noun that names a value of it.
fn stands_for_type(words: &[String], index: usize) -> bool {
    let before = index.checked_sub(1).and_then(|i| words.get(i));
    let after = words.get(index + 1);
    words.len() == 1
        || before.is_some_and(|w| w == "u")
        || (after.is_none() && before.is_some_and(|w| TYPE_VERBS.contains(&w.as_str())))
        || after.is_some_and(|w| VALUE_NOUNS.contains(&w.as_str()))
}

fn is_uri_word(word: &str) -> bool {
    matches!(word, "uri" | "Uri" | "urn" | "Urn" | "url" | "Url")
}

fn names_a_uri(identifier: &str) -> bool {
    words(identifier).iter().any(|w| is_uri_word(w))
}

fn is_string(type_text: &str) -> bool {
    matches!(type_text.trim_end_matches('?'), "string" | "String" | "System.String")
}

fn is_uri(type_text: &str) -> bool {
    matches!(type_text.trim_end_matches('?'), "Uri" | "System.Uri")
}

/// The visible members of the visible types without a base list that are not overrides.
fn declared_members(root: &SyntaxNode) -> Vec<Member<'_>> {
    declared_types(root)
        .into_iter()
        .filter(|d| d.visible && !d.has_base_list() && matches!(d.decl.kind.as_str(), "class_declaration" | "struct_declaration" | "interface_declaration"))
        .flat_map(|d| members(&d))
        .filter(|m| m.visible && !m.has("override"))
        .collect()
}

fn parameters<'a>(member: &Member<'a>) -> Vec<&'a SyntaxNode> {
    child(member.body, "parameter_list").into_iter().flat_map(|l| children(l, "parameter")).collect()
}

/// CA1720: a parameter, method, property, field or event of a visible type has a type name as a
/// word of its name.
#[must_use]
pub fn identifier_contains_type_name(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    for member in declared_members(root) {
        if matches!(member.body.kind.as_str(), "method_declaration" | "constructor_declaration" | "indexer_declaration") {
            found.extend(parameters(&member).into_iter().filter_map(name).filter(|p| names_a_type(&text(p), true)).map(|p| p.span));
        }
        let declared = match member.body.kind.as_str() {
            "method_declaration" | "property_declaration" => child(member.body, "member_name").into_iter().collect(),
            "field_declaration" | "event_declaration" => child(member.body, "variable_declarators")
                .into_iter()
                .flat_map(|l| children(l, "variable_declarator").filter_map(name))
                .collect(),
            _ => Vec::new(),
        };
        found.extend(declared.into_iter().filter(|n| names_a_type(&text(n), false)).map(|n| n.span));
    }
    found
}

/// The parameter types, at each position, that the methods called `method` declare in the type.
fn has_uri_overload(all: &[Member<'_>], method: &str, index: usize) -> bool {
    all.iter().filter(|m| m.body.kind == "method_declaration").any(|m| {
        child(m.body, "member_name").is_some_and(|n| text(n) == method)
            && parameters(m).get(index).and_then(|p| child(p, "type_")).is_some_and(|t| is_uri(&text(t)))
    })
}

/// CA1054, CA1055 and CA1056: a string parameter, return value or property named after a URI.
#[must_use]
pub fn uri_typed_as_string(root: &SyntaxNode) -> Vec<Span> {
    declared_types(root)
        .into_iter()
        .filter(|d| d.visible && !d.has_base_list() && matches!(d.decl.kind.as_str(), "class_declaration" | "struct_declaration" | "interface_declaration"))
        .flat_map(|d| {
            let all = members(&d);
            let mut found = Vec::new();
            for member in all.iter().filter(|m| m.visible && !m.has("override")) {
                match member.body.kind.as_str() {
                    "method_declaration" => found.extend(uri_method(member, &all)),
                    "property_declaration" => found.extend(uri_property(member)),
                    _ => {}
                }
            }
            found
        })
        .collect()
}

fn uri_method(member: &Member<'_>, all: &[Member<'_>]) -> Vec<Span> {
    let method = child(member.body, "member_name").map(text).unwrap_or_default();
    let mut found = Vec::new();
    if names_a_uri(&method) && child(member.body, "return_type").is_some_and(|t| is_string(&text(t))) {
        found.extend(child(member.body, "member_name").map(|n| n.span));
    }
    for (index, parameter) in parameters(member).into_iter().enumerate() {
        let typed = child(parameter, "type_").is_some_and(|t| is_string(&text(t)));
        if typed && name(parameter).is_some_and(|n| names_a_uri(&text(n))) && !has_uri_overload(all, &method, index) {
            found.extend(name(parameter).map(|n| n.span));
        }
    }
    found
}

fn uri_property(member: &Member<'_>) -> Option<Span> {
    let typed = child(member.body, "type_").is_some_and(|t| is_string(&text(t)));
    let named = child(member.body, "member_name")?;
    (typed && names_a_uri(&text(named))).then_some(named.span)
}
