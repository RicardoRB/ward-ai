//! Defaults of type parameters (PEP 696), which tree-sitter-python does not know, as a repair of
//! the shared loop ([`ward_frontend_core::infrastructure::repair`]): each `=` in a type parameter list is parsed
//! as a `,` of the same length, so every position stays, and the builder reads the original text to
//! join the value to the parameter before it.

use super::frontend::first_error_node;
use super::lexer::tokens;
use ward_frontend_core::infrastructure::repair::{
    self, Edit, Failure, Grammar, Lists, ParseText, Repair, RepairExample, Repaired, Tokens, sign_of,
};
use std::collections::HashMap;
use tree_sitter::{Language, Parser, Tree};

/// What tree-sitter-python rejects; it reads nothing wrongly.
const REPAIRS: [Repair<View>; 1] = [Repair {
    name: "type-parameter-default",
    example: "class Box[T = int]:\n    pass",
    edits: type_parameter_defaults,
}];

/// The two lists of Python.
const LISTS: Lists<'static, View> = Lists { rewrites: &[], repairs: &REPAIRS };

/// The tokens of a text, and the edits of each type parameter list with a default.
struct View {
    text: String,
    spans: Vec<(usize, usize)>,
    /// The edits of a list, by the index of the `=` of its first default.
    defaults: HashMap<usize, Vec<Edit>>,
}

impl View {
    fn of(text: &str) -> Self {
        let spans = tokens(text);
        let words: Vec<&str> = spans.iter().map(|&(start, end)| &text[start..end]).collect();
        let defaults = (2..words.len())
            .filter(|&open| opens_type_parameters(&words[open - 2..=open]))
            .filter_map(|open| list_edits(&spans, &words, open))
            .collect();
        Self { text: text.to_owned(), spans, defaults }
    }
}

impl Tokens for View {
    fn count(&self) -> usize {
        self.spans.len()
    }

    fn start(&self, index: usize) -> usize {
        self.spans[index].0
    }

    fn sign(&self, index: usize) -> u64 {
        let word = |i: usize| &self.text[self.spans[i].0..self.spans[i].1];
        sign_of(word, self.spans.len(), index)
    }
}

/// Python on the repair loop.
struct Python;

impl Grammar for Python {
    type Tokens = View;

    fn name(&self) -> &'static str {
        "python"
    }

    fn language(&self) -> Language {
        tree_sitter_python::LANGUAGE.into()
    }

    fn lex(&self, text: &str) -> View {
        View::of(text)
    }

    fn may_rewrite(&self, _: &str) -> bool {
        false
    }

    fn failure(&self, _: &mut Parser, tree: &Tree, _: &View, _: &ParseText) -> Option<Failure> {
        let root = tree.root_node();
        if !root.has_error() {
            return None;
        }
        let error = first_error_node(root);
        Some(Failure { start: error.start_byte(), end: error.end_byte(), rejected: error.start_byte() })
    }
}

/// The tree of `text`, repaired where tree-sitter-python cannot read valid Python. A file that
/// still fails is one whose error is where the code is wrong and not at a default.
pub(super) fn parse(text: String) -> Option<Repaired> {
    repair::parse(&Python, &LISTS, text)
}

/// The examples of the repairs of Python.
pub(crate) fn repair_examples() -> Vec<RepairExample> {
    REPAIRS
        .iter()
        .map(|repair| RepairExample { language: Python.name(), repair: repair.name, text: repair.example })
        .collect()
}

/// The defaults of the type parameter list whose first default has its `=` at token `i`.
fn type_parameter_defaults(view: &View, i: usize) -> Vec<Edit> {
    view.defaults.get(&i).cloned().unwrap_or_default()
}

/// The token of the first `=` and the edits of the list that opens at token `open`, if it has a
/// default.
fn list_edits(spans: &[(usize, usize)], words: &[&str], open: usize) -> Option<(usize, Vec<Edit>)> {
    let defaults = defaults_of(&words[open + 1..]);
    let first = open + 1 + defaults.first()?.equals;
    let overwrite = |token: usize, with: &str| {
        let start = spans[token].0;
        Edit { range: start..start + with.len(), replacement: with.to_owned() }
    };
    let edits = defaults
        .iter()
        .flat_map(|default| {
            let equals = open + 1 + default.equals;
            let star = default.unpacked.then(|| overwrite(equals + 1, " "));
            std::iter::once(overwrite(equals, ",")).chain(star)
        })
        .collect();
    Some((first, edits))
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

#[cfg(test)]
mod tests {
    use super::*;
    use ward_frontend_core::infrastructure::repair::checks::{Read, faults, outline};

    fn read(text: &str, lists: &Lists<View>) -> Read {
        let repaired = repair::parse(&Python, lists, text.to_owned()).expect("parses");
        Read {
            tree: outline(repaired.tree.root_node()),
            failed: repaired.failure.is_some(),
            applied: repaired.applied.iter().map(|applied| applied.name).collect(),
        }
    }

    #[test]
    fn every_repair_of_python_has_an_example_that_needs_it() {
        assert_eq!(faults(Python.name(), &LISTS, read), Vec::<String>::new());
    }

    #[test]
    fn many_places_of_the_repair_are_read_in_one_file() {
        let item = |n: usize| format!("class A{n}[T = int, *Ts = *x]:\n    pass\ndef f{n}[**P = [int]](): pass\n");
        let text: String = (0..300).map(item).collect();
        let repaired = parse(text).expect("parses");
        assert_eq!(repaired.failure, None);
    }

    #[test]
    fn many_places_of_two_alternating_forms_are_read() {
        let pair = |n: usize| format!("class A{n}[T = int]:\n    pass\ndef f{n}[*Ts = *x](): pass\n");
        let text: String = (0..150).map(pair).collect();
        assert_eq!(parse(text).expect("parses").failure, None);
    }

    #[test]
    fn a_broken_file_reports_the_error_and_not_a_default_before_it() {
        let (form, broken) = ("class A[T = int]:\n    pass\n", "def g(:\n    pass\n");
        let alone = parse(broken.to_owned()).expect("parses").failure.expect("fails");
        let repaired = parse(format!("{form}{broken}")).expect("parses").failure.expect("fails");
        assert_eq!(repaired.start, form.len() + alone.start);
    }
}
