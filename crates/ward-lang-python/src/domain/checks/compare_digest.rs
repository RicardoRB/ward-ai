//! The `compare-digest-argument-not-bytes` check: a `hmac.compare_digest` call with an argument
//! that is not known to be `bytes`.
//!
//! The function raises `TypeError` for a `str` that holds a character outside ASCII, so a
//! crafted header or form value turns a refused request into a server error. An argument is
//! known to be `bytes` when it is a bytes literal, the result of `encode`, `digest` or `bytes(...)`,
//! a parameter annotated `bytes`, or a name that the enclosing function only assigns such values.
//! The target of a loop or comprehension has the values of the elements of the list it reads,
//! when the function writes the list in full.
//! A call with a hex-digest argument (the result of `hex` or `hexdigest`, or a name only assigned
//! such a result) is a documented hex comparison of ASCII text and is not reported.

use crate::domain::syntax::ASSIGNMENT_PARTS;
use super::helpers::{of_kinds, unwrap_any};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, leaves, text};

const MODULES: [&str; 2] = ["hmac", "secrets"];
const FUNCTION: &str = "compare_digest";
const BYTES_TYPES: [&str; 3] = ["bytes", "bytearray", "memoryview"];
const BYTES_METHODS: [&str; 11] = [
    "encode",
    "digest",
    "to_bytes",
    "b64encode",
    "b64decode",
    "urlsafe_b64encode",
    "urlsafe_b64decode",
    "unhexlify",
    "hexlify",
    "token_bytes",
    "urandom",
];
const HEX_METHODS: [&str; 2] = ["hex", "hexdigest"];
const DEPTH_LIMIT: usize = 4;

/// The calls of `compare_digest` that have an argument not known to be `bytes`.
#[must_use]
pub fn compare_digest_argument_not_bytes(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let imported = imports_function(root);
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter_map(|visit| {
            let arguments = compare_arguments(visit.node, imported)?;
            let scope = enclosing_scope(&visit, root);
            let hex_comparison = arguments.iter().any(|argument| known_hex_text(argument, scope, 0));
            let unknown = arguments.iter().any(|argument| !known_bytes(argument, scope, 0));
            (unknown && !hex_comparison).then(|| Hit::at(visit.node.span))
        })
        .collect()
}

fn imports_function(root: &SyntaxNode) -> bool {
    of_kinds(root, &["import_from"]).iter().any(|visit| {
        let words = text(visit.node);
        words.contains(FUNCTION) && MODULES.iter().any(|module| words.starts_with(&format!("from{module}import")))
    })
}

fn enclosing_scope<'t>(visit: &Visit<'t>, root: &'t SyntaxNode) -> &'t SyntaxNode {
    visit
        .ancestors
        .iter()
        .rev()
        .find(|ancestor| ancestor.kind == "funcdef")
        .copied()
        .unwrap_or(root)
}

/// The two positional arguments of a `compare_digest` call.
fn compare_arguments(call: &SyntaxNode, imported: bool) -> Option<Vec<&SyntaxNode>> {
    let rest = match call.children.as_slice() {
        [atom, attribute, call_trailer]
            if is_module(atom) && attribute_name(attribute).as_deref() == Some(FUNCTION) =>
        {
            call_trailer
        }
        [atom, call_trailer] if imported && plain_name(atom).as_deref() == Some(FUNCTION) => call_trailer,
        _ => return None,
    };
    let arguments = call_arguments(rest)?;
    (arguments.len() == 2).then_some(arguments)
}

fn is_module(atom: &SyntaxNode) -> bool {
    plain_name(atom).is_some_and(|name| MODULES.contains(&name.as_str()))
}

fn plain_name(atom: &SyntaxNode) -> Option<String> {
    (atom.kind == "atom" && atom.children.len() == 1 && atom.children[0].kind == "name")
        .then(|| text(&atom.children[0]))
}

fn attribute_name(trailer: &SyntaxNode) -> Option<String> {
    let parts = trailer.children.as_slice();
    (trailer.kind == "trailer" && parts.len() == 2 && text(&parts[0]) == ".").then(|| text(&parts[1]))
}

/// The positional arguments of a call trailer; none when one is a keyword or a star argument.
fn call_arguments(trailer: &SyntaxNode) -> Option<Vec<&SyntaxNode>> {
    let parts = trailer.children.as_slice();
    if trailer.kind != "trailer" || parts.first().map(text).as_deref() != Some("(") {
        return None;
    }
    let inside: Vec<&SyntaxNode> = parts.iter().filter(|part| part.kind == "arglist" || part.kind == "argument").collect();
    let arguments: Vec<&SyntaxNode> = match inside.as_slice() {
        [list] if list.kind == "arglist" => list.children.iter().filter(|part| part.kind == "argument").collect(),
        other => other.to_vec(),
    };
    arguments.iter().all(|argument| argument.children.len() == 1).then_some(arguments)
}

fn known_bytes(expression: &SyntaxNode, scope: &SyntaxNode, depth: usize) -> bool {
    let node = unwrap_any(expression);
    match node.kind.as_str() {
        "STRING" => bytes_literal(&text(node)),
        "atom" => !node.children.is_empty() && node.children.iter().all(|part| part.kind == "STRING" && bytes_literal(&text(part))),
        "NAME" => depth < DEPTH_LIMIT && name_is_bytes(&text(node), scope, depth),
        "atom_expr" => call_returns_bytes(node),
        _ => false,
    }
}

/// Whether `expression` is the result of a `hex` or `hexdigest` call, or a name that the
/// enclosing function only assigns such results.
fn known_hex_text(expression: &SyntaxNode, scope: &SyntaxNode, depth: usize) -> bool {
    let node = unwrap_any(expression);
    match node.kind.as_str() {
        "NAME" => depth < DEPTH_LIMIT && name_is_hex_text(&text(node), scope, depth),
        "atom_expr" => call_returns_hex_text(node),
        _ => false,
    }
}

fn call_returns_hex_text(call: &SyntaxNode) -> bool {
    match call.children.as_slice() {
        [_, .., method, last] => call_arguments(last).is_some() && attribute_name(method).is_some_and(|name| HEX_METHODS.contains(&name.as_str())),
        _ => false,
    }
}

fn name_is_hex_text(name: &str, scope: &SyntaxNode, depth: usize) -> bool {
    if parameter_is_bytes(scope, name).is_some() {
        return false;
    }
    let values = assigned_values(scope, name);
    !values.is_empty() && values.iter().all(|value| known_hex_text(value, scope, depth + 1))
}

fn bytes_literal(token: &str) -> bool {
    let prefix: String = token.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    prefix.to_ascii_lowercase().contains('b')
}

fn call_returns_bytes(call: &SyntaxNode) -> bool {
    let parts = call.children.as_slice();
    let Some((last, before)) = parts.split_last() else {
        return false;
    };
    if call_arguments(last).is_none() {
        return false;
    }
    match before {
        [atom] => plain_name(atom).is_some_and(|name| BYTES_TYPES.contains(&name.as_str())),
        [.., receiver, method] => attribute_name(method).is_some_and(|name| bytes_method(&name, receiver, before.len())),
        [] => false,
    }
}

fn bytes_method(name: &str, receiver: &SyntaxNode, length: usize) -> bool {
    BYTES_METHODS.contains(&name) || (length == 2 && literal_bytes_atom(receiver))
}

fn literal_bytes_atom(atom: &SyntaxNode) -> bool {
    atom.kind == "atom" && atom.children.iter().all(|part| part.kind == "STRING" && bytes_literal(&text(part)))
}

/// Whether `name` is a `bytes` parameter, or only assigned values known to be `bytes`.
fn name_is_bytes(name: &str, scope: &SyntaxNode, depth: usize) -> bool {
    if let Some(annotated_bytes) = parameter_is_bytes(scope, name) {
        return annotated_bytes;
    }
    let Some(mut values) = looped_values(scope, name, depth) else {
        return false;
    };
    values.extend(assigned_values(scope, name));
    !values.is_empty() && values.iter().all(|value| known_bytes(value, scope, depth + 1))
}

/// The target and iterable of every `for` statement and comprehension clause of `scope`.
fn loops(scope: &SyntaxNode) -> Vec<(&SyntaxNode, &SyntaxNode)> {
    of_kinds(scope, &["for_stmt", "comp_for"])
        .into_iter()
        .filter_map(|visit| {
            let parts = visit.node.children.as_slice();
            let target = parts.iter().position(|part| text(part) == "for")?;
            let within = parts.iter().position(|part| text(part) == "in")?;
            Some((parts.get(target + 1)?, parts.get(within + 1)?))
        })
        .collect()
}

/// The values the loops of `scope` give `name`; `None` when one of them is not known.
fn looped_values<'t>(scope: &'t SyntaxNode, name: &str, depth: usize) -> Option<Vec<&'t SyntaxNode>> {
    let mut values = Vec::new();
    for (target, iterable) in loops(scope) {
        if leaves(target).iter().any(|leaf| text(leaf) == name) {
            (text(target) == name).then_some(())?;
            values.extend(elements(iterable, scope, depth)?);
        }
    }
    Some(values)
}

/// The expressions whose values `iterable` holds: those of a list or tuple written here, or of a
/// name that only holds such lists.
fn elements<'t>(iterable: &'t SyntaxNode, scope: &'t SyntaxNode, depth: usize) -> Option<Vec<&'t SyntaxNode>> {
    let node = unwrap_any(iterable);
    match node.kind.as_str() {
        "NAME" if depth < DEPTH_LIMIT => list_elements(&text(node), scope, depth + 1),
        "atom" => displayed_elements(node),
        _ => None,
    }
}

fn displayed_elements(atom: &SyntaxNode) -> Option<Vec<&SyntaxNode>> {
    let [open, inner @ .., _] = atom.children.as_slice() else {
        return None;
    };
    let bracket = text(open);
    if bracket != "[" && bracket != "(" {
        return None;
    }
    let [list] = inner else {
        return inner.is_empty().then(Vec::new);
    };
    let comprehension = list.children.iter().any(|part| part.kind == "comp_for");
    let comma = list.children.iter().any(|part| text(part) == ",");
    // `(x)` is `x` itself, not a tuple that holds it.
    if list.kind != "testlist_comp" || (bracket == "(" && !comprehension && !comma) {
        return None;
    }
    let held = list.children.iter().filter(|part| part.kind != "comp_for" && text(part) != ",");
    Some(held.collect())
}

/// The elements of the list `name`, when every use of the name assigns it, appends to it or loops
/// over it; any other use may change what it holds.
fn list_elements<'t>(name: &str, scope: &'t SyntaxNode, depth: usize) -> Option<Vec<&'t SyntaxNode>> {
    if parameter_is_bytes(scope, name).is_some() {
        return None;
    }
    let assigned = assigned_values(scope, name);
    let appended = appended_values(scope, name);
    let looped = loops(scope).iter().filter(|(_, iterable)| text(unwrap_any(iterable)) == name).count();
    let uses = leaves(scope).iter().filter(|leaf| text(leaf) == name).count();
    if assigned.is_empty() || uses != assigned.len() + appended.len() + looped {
        return None;
    }
    let mut values = appended;
    for value in assigned {
        values.extend(elements(value, scope, depth)?);
    }
    Some(values)
}

fn appended_values<'t>(scope: &'t SyntaxNode, name: &str) -> Vec<&'t SyntaxNode> {
    of_kinds(scope, &["atom_expr"])
        .into_iter()
        .filter_map(|visit| {
            let [atom, method, call] = visit.node.children.as_slice() else {
                return None;
            };
            let appends = plain_name(atom).as_deref() == Some(name) && attribute_name(method).as_deref() == Some("append");
            let arguments = appends.then(|| call_arguments(call)).flatten()?;
            arguments.first().copied()
        })
        .collect()
}

/// For a parameter of the function `scope`, whether its annotation says `bytes`; `None` when the
/// name is no parameter of it.
fn parameter_is_bytes(scope: &SyntaxNode, name: &str) -> Option<bool> {
    if scope.kind != "funcdef" {
        return None;
    }
    of_kinds(scope, &["tfpdef"]).into_iter().find_map(|visit| {
        let parts = visit.node.children.as_slice();
        let is_parameter = parts.first().is_some_and(|first| text(first) == name);
        is_parameter.then(|| parts.get(2).is_some_and(|annotation| BYTES_TYPES.contains(&text(annotation).as_str())))
    })
}

fn assigned_values<'t>(scope: &'t SyntaxNode, name: &str) -> Vec<&'t SyntaxNode> {
    of_kinds(scope, &["expr_stmt"])
        .into_iter()
        .filter_map(|visit| {
            let parts = visit.node.children.as_slice();
            let simple = parts.len() == ASSIGNMENT_PARTS && text(&parts[1]) == "=" && text(&parts[0]) == name;
            simple.then(|| &parts[2])
        })
        .collect()
}
