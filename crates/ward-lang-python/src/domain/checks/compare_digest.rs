//! The `compare-digest-argument-not-bytes` check: a `hmac.compare_digest` call with an argument
//! that is not known to be `bytes`.
//!
//! The function raises `TypeError` for a `str` that holds a character outside ASCII, so a
//! crafted header or form value turns a refused request into a server error. An argument is
//! known to be `bytes` when it is a bytes literal, the result of `encode`, `digest` or `bytes(...)`,
//! a parameter annotated `bytes`, or a name that the enclosing function only assigns such values.

use super::helpers::{of_kinds, unwrap_any};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, text};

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
            let unknown = arguments.iter().any(|argument| !known_bytes(argument, scope, 0));
            unknown.then(|| Hit::at(visit.node.span))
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
    let values = assigned_values(scope, name);
    !values.is_empty() && values.iter().all(|value| known_bytes(value, scope, depth + 1))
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
            let simple = parts.len() == 3 && text(&parts[1]) == "=" && text(&parts[0]) == name;
            simple.then(|| &parts[2])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::compare_digest_argument_not_bytes;
    use crate::domain::checks::support::hit_lines;

    fn lines(source: &str) -> Vec<usize> {
        hit_lines(compare_digest_argument_not_bytes, source)
    }

    #[test]
    fn a_call_through_hmac_or_secrets_with_an_unknown_argument_is_reported() {
        let source = "import hmac\nimport secrets\nhmac.compare_digest(a, b)\nsecrets.compare_digest(a, b'x')\nhmac.digest(a, b)\nother.compare_digest(a, b)\n";
        assert_eq!(lines(source), [3, 4]);
    }

    #[test]
    fn a_bare_call_counts_only_when_the_function_is_imported_from_hmac_or_secrets() {
        assert_eq!(lines("from hmac import compare_digest\ncompare_digest(a, b)\n"), [2]);
        assert_eq!(lines("from secrets import compare_digest\ncompare_digest(a, b)\n"), [2]);
        assert!(lines("compare_digest(a, b)\n").is_empty());
        assert!(lines("from other import compare_digest\ncompare_digest(a, b)\n").is_empty());
        assert!(lines("from hmac import new\ncompare_digest(a, b)\n").is_empty());
    }

    #[test]
    fn only_a_call_with_two_plain_positional_arguments_is_read() {
        assert!(lines("import hmac\nhmac.compare_digest(a)\n").is_empty());
        assert!(lines("import hmac\nhmac.compare_digest(a, b, c)\n").is_empty());
        assert!(lines("import hmac\nhmac.compare_digest(a, key=b)\n").is_empty());
        assert!(lines("import hmac\nhmac.compare_digest(*a)\n").is_empty());
        assert!(lines("import hmac\n[hmac].compare_digest(a, b)\n").is_empty());
    }

    #[test]
    fn bytes_literals_and_bytes_calls_are_known_bytes() {
        let known = [
            "b'x'",
            "B'x'",
            "rb'x'",
            "b'a' b'b'",
            "x.encode()",
            "x.digest()",
            "bytes(x)",
            "bytearray(x)",
            "b','.join(parts)",
            "b'x'.upper()",
        ];
        for argument in known {
            let source = format!("import hmac\nhmac.compare_digest({argument}, b'')\n");
            assert!(lines(&source).is_empty(), "{argument}");
        }
    }

    #[test]
    fn a_str_or_an_unknown_expression_is_not_known_bytes() {
        let unknown = [
            "'x'",
            "'a' 'b'",
            "b'a' 'b'",
            "[a]",
            "x.strip()",
            "x.encode[0]",
            "x.encode(errors='ignore')",
            "','.join(parts)",
            "s.join(parts)",
            "y.z.join(parts)",
            "str(x)",
            "x",
        ];
        for argument in unknown {
            let source = format!("import hmac\nhmac.compare_digest({argument}, b'')\n");
            assert_eq!(lines(&source), [2], "{argument}");
        }
    }

    #[test]
    fn a_parameter_is_bytes_only_when_it_is_annotated_so() {
        let source = "import hmac\ndef f(a: bytes, b: str, c, d: memoryview):\n    hmac.compare_digest(a, d)\n    hmac.compare_digest(a, b)\n    hmac.compare_digest(a, c)\n";
        assert_eq!(lines(source), [4, 5]);
    }

    #[test]
    fn a_name_is_bytes_when_the_function_only_assigns_bytes_to_it() {
        let source = "import hmac\ndef f(x):\n    a = b'x'\n    b = x.encode()\n    c = b'x'\n    c = x\n    hmac.compare_digest(a, b)\n    hmac.compare_digest(a, c)\n    hmac.compare_digest(a, never)\n";
        assert_eq!(lines(source), [8, 9]);
    }

    #[test]
    fn a_chain_of_assignments_is_followed_to_a_limited_depth() {
        let short = "import hmac\ndef f():\n    a = b\n    b = c\n    c = b'x'\n    hmac.compare_digest(a, b'')\n";
        assert!(lines(short).is_empty());
        let long = "import hmac\ndef f():\n    a = b\n    b = c\n    c = d\n    d = e\n    e = b'x'\n    hmac.compare_digest(a, b'')\n";
        assert_eq!(lines(long), [8]);
    }

    #[test]
    fn a_cycle_of_assignments_ends_with_an_unknown_argument() {
        let source = "import hmac\ndef f():\n    a = b\n    b = a\n    hmac.compare_digest(a, b'')\n";
        assert_eq!(lines(source), [5]);
    }
}
