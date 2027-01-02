//! `encryptor-iv-mismatch`: a symmetric encryptor that is created with an initialization vector
//! that is a constant. A constant vector repeats for every message, so equal plaintexts give equal
//! ciphertexts and the cipher modes that need a fresh vector lose their guarantee. Two shapes are
//! reported, each only when the vector is not an array written in the call or the assignment
//! (`static-iv` reports those): `CreateEncryptor(key, iv)` whose `iv` is constant, and `CreateEncryptor()` on a
//! variable whose body assigns `IV` only constants. A constant is a byte array written out or
//! sized (`new byte[16]`, `{ 1, 2 }`), the bytes of a string literal or the decoding of one, a
//! local that is only given such values, or a field of the file that is initialized with one. A
//! vector of unknown origin is not reported, nor is one that comes from `GenerateIV`.

use super::library::{MemberCall, as_call, core, type_of};
use super::scope_values::{assigned_values, scopes, value_of, walk};
use crate::domain::syntax::{child, children, is_assignment, name_text, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("encryptor-iv-mismatch", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = &["primary_expression", "argument_value"];
/// The algorithms whose `CreateEncryptor` the rule reads, by the type of the receiver. The call is
/// not resolved to a method, because a vector of unknown type would leave the overload open.
const ALGORITHMS: [&str; 9] = [
    "System.Security.Cryptography.SymmetricAlgorithm",
    "System.Security.Cryptography.Aes",
    "System.Security.Cryptography.AesManaged",
    "System.Security.Cryptography.AesCryptoServiceProvider",
    "System.Security.Cryptography.Rijndael",
    "System.Security.Cryptography.RijndaelManaged",
    "System.Security.Cryptography.DES",
    "System.Security.Cryptography.TripleDES",
    "System.Security.Cryptography.RC2",
];

/// The names of the fields of the file with the text each is initialized with.
type Fields = HashMap<String, Vec<String>>;

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut fields = Fields::new();
    collect_fields(root, &mut fields);
    let mut found = Vec::new();
    for scope in scopes(root) {
        let locals = assigned_values(scope);
        let known = Known { fields: &fields, locals: &locals, parameters: parameter_names(scope) };
        walk(scope, &mut |node| {
            if as_call(node).is_some_and(|call| encrypts(&call, types) && constant_vector(&call, scope, &known)) {
                found.push(node.span);
            }
        });
    }
    found
}

struct Known<'a> {
    fields: &'a Fields,
    locals: &'a [(String, Vec<&'a SyntaxNode>)],
    parameters: Vec<String>,
}

fn encrypts(call: &MemberCall, types: &UnitTypeFacts) -> bool {
    call.name == "CreateEncryptor" && type_of(types, call.receiver).is_some_and(|t| t.array_depth == 0 && ALGORITHMS.contains(&t.name.as_str()))
}

fn constant_vector(call: &MemberCall, scope: &SyntaxNode, known: &Known) -> bool {
    match call.args.as_slice() {
        [_, iv] => !is_array_creation(iv) && constant_node(iv, known),
        [] => assigned_constant_vector(&text(core(call.receiver)), scope, known),
        _ => false,
    }
}

/// Whether the body assigns `receiver.IV` at least once and only constants.
fn assigned_constant_vector(receiver: &str, scope: &SyntaxNode, known: &Known) -> bool {
    let target = format!("{receiver}.IV");
    let mut values = Vec::new();
    walk(scope, &mut |node| {
        if is_assignment(node) && text(&node.children[0]) == target {
            values.push(&node.children[2]);
        }
    });
    values.iter().any(|value| !is_array_creation(value)) && values.iter().all(|value| constant_node(value, known))
}

/// An array written in place, which `static-iv` reports already.
fn is_array_creation(node: &SyntaxNode) -> bool {
    squeeze(&text(value_of(node))).starts_with("newbyte[")
}

fn constant_node(node: &SyntaxNode, known: &Known) -> bool {
    let value = value_of(node);
    let written = squeeze(&text(value));
    if is_name(&written) {
        return constant_name(&written, known);
    }
    constant_text(&written)
}

/// A local given only constants, or a field of the file initialized with one.
fn constant_name(name: &str, known: &Known) -> bool {
    if known.parameters.iter().any(|p| p == name) {
        return false;
    }
    if let Some((_, values)) = known.locals.iter().find(|(local, _)| local == name) {
        return values.iter().all(|v| constant_text(&squeeze(&text(value_of(v)))));
    }
    known.fields.get(name).is_some_and(|inits| inits.iter().all(|init| constant_text(init)))
}

/// The text of a constant byte value, without white space.
fn constant_text(written: &str) -> bool {
    if let Some(rest) = written.strip_prefix("newbyte[") {
        return sized_or_listed(rest);
    }
    if let Some(list) = written.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) {
        return elements_are_numbers(list);
    }
    let encoded = ["Encoding.", "System.Text.Encoding."].iter().any(|start| written.starts_with(start)) && decodes_literal(written, ".GetBytes(");
    let converted = ["Convert.FromBase64String(", "Convert.FromHexString(", "System.Convert.FromBase64String(", "System.Convert.FromHexString("].iter().any(|start| written.starts_with(start) && decodes_literal(written, start));
    encoded || converted
}

/// `16]` or `]{1,2}` or `16]{...}`: what follows `new byte[`.
fn sized_or_listed(rest: &str) -> bool {
    let Some((size, tail)) = rest.split_once(']') else { return false };
    let sized = size.is_empty() || size.chars().all(|c| c.is_ascii_digit());
    let listed = match tail {
        "" => !size.is_empty(),
        _ => tail.strip_prefix('{').and_then(|t| t.strip_suffix('}')).is_some_and(elements_are_numbers),
    };
    sized && listed
}

fn elements_are_numbers(list: &str) -> bool {
    let elements: Vec<&str> = list.split(',').filter(|e| !e.is_empty()).collect();
    !elements.is_empty() && elements.iter().all(|e| e.starts_with(|c: char| c.is_ascii_digit()))
}

/// Whether the text is the call that starts with `call`, whose one argument is a string literal.
fn decodes_literal(written: &str, call: &str) -> bool {
    let Some(at) = written.find(call) else { return false };
    let argument = &written[at + call.len()..];
    argument.starts_with('"') && argument.ends_with("\")") && argument.matches('"').count() == 2
}

fn squeeze(written: &str) -> String {
    written.chars().filter(|c| !c.is_whitespace()).collect()
}

fn is_name(written: &str) -> bool {
    !written.is_empty() && written.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !written.starts_with(|c: char| c.is_ascii_digit())
}

fn collect_fields(node: &SyntaxNode, fields: &mut Fields) {
    if node.kind == "field_declaration" {
        for declarator in child(node, "variable_declarators").into_iter().flat_map(|list| children(list, "variable_declarator")) {
            let init = text(declarator).split_once('=').map(|(_, value)| squeeze(value)).unwrap_or_default();
            fields.entry(name_text(declarator)).or_default().push(init);
        }
    }
    node.children.iter().for_each(|c| collect_fields(c, fields));
}

fn parameter_names(scope: &SyntaxNode) -> Vec<String> {
    child(scope, "parameter_list").into_iter().flat_map(|list| children(list, "parameter")).map(name_text).collect()
}
