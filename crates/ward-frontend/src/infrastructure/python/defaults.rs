//! Defaults of type parameters (PEP 696), which tree-sitter-python does not know: each `=` in a
//! type parameter list is parsed as a `,` of the same length, so every position stays, and the
//! builder reads the original text to join the value to the parameter before it.

use super::frontend::first_error_node;
use super::layout::leaves;
use tree_sitter::{Parser, Tree};

/// The tree of `text` with its type parameter defaults masked when it fails later than `broken`,
/// or not at all, so that an error is reported where the code is wrong and not at a default.
pub(super) fn reparse(parser: &mut Parser, text: &str, broken: Tree) -> Tree {
    let Some(masked) = masked(text, &leaves(broken.root_node())) else {
        return broken;
    };
    match parser.parse(&masked, None) {
        Some(tree) if failure(&tree) > failure(&broken) => tree,
        _ => broken,
    }
}

/// Where `tree` first fails, or past every place when it does not.
fn failure(tree: &Tree) -> usize {
    let root = tree.root_node();
    if root.has_error() {
        first_error_node(root).start_byte()
    } else {
        usize::MAX
    }
}

fn masked(text: &str, leaves: &[(usize, usize)]) -> Option<String> {
    let words: Vec<&str> = leaves.iter().map(|&(start, end)| &text[start..end]).collect();
    let mut bytes = text.as_bytes().to_vec();
    let mut changed = false;
    for open in 2..words.len() {
        if !opens_type_parameters(&words[open - 2..=open]) {
            continue;
        }
        for default in defaults_of(&words[open + 1..]) {
            let equals = open + 1 + default.equals;
            bytes[leaves[equals].0] = b',';
            if default.unpacked {
                bytes[leaves[equals + 1].0] = b' ';
            }
            changed = true;
        }
    }
    changed.then(|| String::from_utf8(bytes).ok()).flatten()
}

/// Whether `words` are `class Name [`, `def name [` or `type Name [`.
fn opens_type_parameters(words: &[&str]) -> bool {
    matches!(words[0], "class" | "def" | "type")
        && words[1].starts_with(|first: char| first == '_' || first.is_alphabetic())
        && words[2] == "["
}

/// The `=` of a default in the words of a list, and whether a `*` unpacks its value.
struct DefaultValue {
    equals: usize,
    unpacked: bool,
}

/// The defaults of the list whose words follow its `[`.
fn defaults_of(list: &[&str]) -> Vec<DefaultValue> {
    own_words(list)
        .split_inclusive(|&at| ends_parameter(list[at]))
        .filter_map(|parameter| default_of(list, parameter))
        .collect()
}

fn ends_parameter(word: &str) -> bool {
    matches!(word, "," | "]" | ")" | "}")
}

/// The places of the words of the list itself: not inside brackets or the parameters of a lambda,
/// up to the bracket that closes the list.
fn own_words(list: &[&str]) -> Vec<usize> {
    let (mut depth, mut lambdas, mut found) = (0_usize, 0_usize, Vec::new());
    for (at, &word) in list.iter().enumerate() {
        match word {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" if depth == 0 => {
                found.push(at);
                break;
            }
            ")" | "]" | "}" => depth -= 1,
            "lambda" if depth == 0 => lambdas += 1,
            ":" if depth == 0 && lambdas > 0 => lambdas -= 1,
            _ if depth == 0 && lambdas == 0 => found.push(at),
            _ => {}
        }
    }
    found
}

/// The default of one parameter, given by the places of its own words and of the word that ends it.
/// An `=` without a value, before a bound, or with a `*` value for a parameter without a `*` is
/// left, as is a second `=`, so each stays a syntax error.
fn default_of(list: &[&str], parameter: &[usize]) -> Option<DefaultValue> {
    let (&first, &end) = (parameter.first()?, parameter.last()?);
    let at = parameter.iter().position(|&at| list[at] == "=")?;
    let equals = parameter[at];
    let value = *list.get(equals + 1)?;
    let unpacked = value == "*";
    // The lexer may give the `**` of a broken line as two words.
    let doubled = value == "**" || unpacked && list.get(equals + 2) == Some(&"*");
    let valid = ends_parameter(list[end])
        && equals + 1 < end
        && !doubled
        && (!unpacked || list[first] == "*")
        && parameter[at + 1..].iter().all(|&at| list[at] != ":");
    valid.then_some(DefaultValue { equals, unpacked })
}
