//! Valid Java that tree-sitter-java 0.23.5 rejects or reads wrongly, as the two lists of the shared
//! repair loop ([`ward_frontend_core::infrastructure::repair`]): the qualifier of a record pattern type, `final`
//! after `case` and on a record pattern component, and annotated varargs. The newer constructs it
//! reports an error for and the shape pass still reads are tolerated (see
//! [`first_error`](super::frontend::first_error)).

use super::frontend::first_error;
use super::record_patterns::{CallPatterns, ComponentFinals, RecordPatterns};
use super::record_types::{Qualifier, Range, Scanner, tokens};
use super::varargs::{self, Swapped};
use ward_frontend_core::infrastructure::repair::{
    self, Edit, Failure, Grammar, Lists, ParseText, Repair, RepairExample, Repaired, Tokens, sign_of,
};
use std::collections::HashMap;
use tree_sitter::{Language, Node, Parser, Tree};

/// What tree-sitter-java reads wrongly without an error.
const REWRITES: [Repair<View>; 1] = [Repair {
    name: "call-like-record-qualifier",
    example: "class C { void m(Object o) { switch (o) { case J.Empty() -> use(0); default -> use(1); } } }",
    edits: call_like_qualifiers,
}];

/// What tree-sitter-java rejects. The last one moves bytes, the others only blank them.
const REPAIRS: [Repair<View>; 4] = [
    Repair {
        name: "record-qualifier",
        example: "class C { void m(Object o) { if (o instanceof J.Some(int n)) { use(n); } } }",
        edits: record_qualifiers,
    },
    Repair {
        name: "case-final",
        example: "class C { void m(Object o) { switch (o) { case final String s -> use(s); default -> use(0); } } }",
        edits: case_final,
    },
    Repair {
        name: "component-final",
        example: "class C { void m(Object o) { if (o instanceof Point(final int x, final int y)) { use(x); } } }",
        edits: component_finals,
    },
    Repair {
        name: "annotated-varargs",
        example: "class C { void m(String @Nullable ... values) { } }",
        edits: annotated_varargs,
    },
];

/// The two lists of Java.
const LISTS: Lists<'static, View> = Lists { rewrites: &REWRITES, repairs: &REPAIRS };

/// The tokens of a text, as the repairs read them.
struct View {
    text: String,
    tokens: Vec<Range>,
    /// The edit of each annotation group before an ellipsis, by the byte where it starts.
    varargs: HashMap<usize, Edit>,
}

impl View {
    fn of(text: &str) -> Self {
        Self { text: text.to_owned(), tokens: tokens(text), varargs: varargs::moves(text) }
    }

    fn scanner(&self) -> Scanner<'_> {
        Scanner { text: &self.text, tokens: &self.tokens }
    }
}

impl Tokens for View {
    fn count(&self) -> usize {
        self.tokens.len()
    }

    fn start(&self, index: usize) -> usize {
        self.tokens[index].0
    }

    fn sign(&self, index: usize) -> u64 {
        let word = |i: usize| &self.text[self.tokens[i].0..self.tokens[i].1];
        sign_of(word, self.tokens.len(), index)
    }
}

/// Java on the repair loop.
struct Java;

impl Grammar for Java {
    type Tokens = View;

    fn name(&self) -> &'static str {
        "java"
    }

    fn language(&self) -> Language {
        tree_sitter_java::LANGUAGE.into()
    }

    fn lex(&self, text: &str) -> View {
        View::of(text)
    }

    fn may_rewrite(&self, text: &str) -> bool {
        text.contains("case")
    }

    fn failure(&self, _: &mut Parser, tree: &Tree, _: &View, _: &ParseText) -> Option<Failure> {
        let error = first_error(tree.root_node())?;
        Some(Failure { start: error.start_byte(), end: error.end_byte(), rejected: error.start_byte() })
    }
}

/// The tree of `text`, rewritten and repaired where tree-sitter-java cannot read valid Java.
pub(super) fn parse(text: String) -> Option<Repaired> {
    repair::parse(&Java, &LISTS, text)
}

/// The tree that names the place of the error of a file that is not read: that of `text` with
/// every qualifier and every `final` of a pattern blanked, wherever it stands, and no annotation
/// moved. The loop stops at another place in a broken file, as it changes only what it needs; this
/// one is where the error has always been reported.
pub(super) fn tree_of_the_error(text: String) -> Option<Tree> {
    let view = View::of(&text);
    let mut parsed = text;
    for qualifier in RecordPatterns(view.scanner()).qualifiers() {
        for edit in blank_qualifiers(vec![qualifier]) {
            repair::overwrite(&mut parsed, &edit);
        }
    }
    for edit in (0..view.count()).flat_map(|at| case_final(&view, at)) {
        repair::overwrite(&mut parsed, &edit);
    }
    let mut parser = Parser::new();
    parser.set_language(&Java.language()).ok()?;
    let mut tree = parser.parse(&parsed, None)?;
    // A `final` on a component shows only in the errors: clear those they name and parse again.
    while tree.root_node().has_error() {
        let misread = misread_finals(&view, &parsed, tree.root_node());
        if misread.is_empty() {
            break;
        }
        for edit in misread {
            repair::overwrite(&mut parsed, &edit);
        }
        tree = parser.parse(&parsed, None)?;
    }
    Some(tree)
}

/// Each `final` of `parsed` after a `(` or `,` where the grammar went wrong in a record pattern,
/// blanked: the recovery leaves an `ERROR`, an error in the record pattern body, or reads the
/// pattern as a lambda inside a `case` label.
fn misread_finals(view: &View, parsed: &str, root: Node) -> Vec<Edit> {
    let scanner = view.scanner();
    (1..view.count())
        .filter(|&at| scanner.word(at) == "final" && matches!(scanner.word(at - 1), "(" | ","))
        .map(|at| view.tokens[at])
        .filter(|&(from, to)| parsed.get(from..to) == Some("final"))
        .filter(|&(from, to)| root.descendant_for_byte_range(from, to).is_some_and(misread_component))
        .map(blank)
        .collect()
}

/// Whether `node` sits in a place where the grammar misread a record pattern component.
fn misread_component(node: Node) -> bool {
    let mut up = std::iter::successors(Some(node), |n| n.parent());
    up.any(|n| {
        n.is_error()
            || (n.kind() == "record_pattern_body" && n.has_error())
            || (n.kind() == "lambda_expression"
                && std::iter::successors(n.parent(), |p| p.parent()).any(|p| p.kind() == "switch_label"))
    })
}

/// What the shape pass has to put back.
pub(super) struct Changes {
    pub(super) qualifiers: Vec<Qualifier>,
    pub(super) finals: Vec<Range>,
    /// The source with the annotations that were moved, when there are any.
    pub(super) swapped: Option<Swapped>,
}

/// What `parsed`, the parse text made of `source`, has changed.
pub(super) fn changes(source: &str, parsed: &str) -> Changes {
    if source.len() == parsed.len() && source.bytes().zip(parsed.bytes()).all(|(a, b)| a == b || a == 0) {
        return Changes { qualifiers: Vec::new(), finals: Vec::new(), swapped: None };
    }
    let found = tokens(source);
    let scanner = Scanner { text: source, tokens: &found };
    let blank = |&(from, to): &Range| parsed.get(from..to).is_some_and(|text| text.trim().is_empty());
    let mut qualifiers = RecordPatterns(scanner).qualifiers();
    qualifiers.retain(|qualifier| qualifier.parts.iter().all(blank));
    let finals = (0..found.len()).filter(|&at| scanner.word(at) == "final").map(|at| found[at]).filter(blank).collect();
    let swapped = varargs::swap(source, |edit| parsed.get(edit.range.clone()) == Some(edit.replacement.as_str()));
    Changes { qualifiers, finals, swapped }
}

/// The examples of the rewrites and repairs of Java.
pub(crate) fn repair_examples() -> Vec<RepairExample> {
    REWRITES
        .iter()
        .chain(&REPAIRS)
        .map(|repair| RepairExample { language: Java.name(), repair: repair.name, text: repair.example })
        .collect()
}

/// Each identifier and dot of the qualifiers, blanked.
fn blank_qualifiers(qualifiers: Vec<Qualifier>) -> Vec<Edit> {
    qualifiers.into_iter().flat_map(|qualifier| qualifier.parts).map(blank).collect()
}

fn blank((from, to): Range) -> Edit {
    Edit { range: from..to, replacement: " ".repeat(to - from) }
}

fn call_like_qualifiers(view: &View, i: usize) -> Vec<Edit> {
    blank_qualifiers(CallPatterns(view.scanner()).qualifiers_read_as_calls(i))
}

fn record_qualifiers(view: &View, i: usize) -> Vec<Edit> {
    blank_qualifiers(RecordPatterns(view.scanner()).qualifiers_at(i))
}

/// The `final` at token `i` that follows a `case` with only white space between: the grammar has
/// none in a `case` pattern (javac accepts it, JLS 14.30.1) and recovers into a tree with no
/// pattern.
fn case_final(view: &View, i: usize) -> Vec<Edit> {
    let scanner = view.scanner();
    let after_case = i > 0 && scanner.word(i) == "final" && scanner.word(i - 1) == "case";
    if !after_case || !view.text[view.tokens[i - 1].1..view.tokens[i].0].trim().is_empty() {
        return Vec::new();
    }
    vec![blank(view.tokens[i])]
}

fn component_finals(view: &View, i: usize) -> Vec<Edit> {
    ComponentFinals(view.scanner()).at(i).into_iter().map(blank).collect()
}

fn annotated_varargs(view: &View, i: usize) -> Vec<Edit> {
    view.varargs.get(&view.tokens[i].0).cloned().into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_frontend_core::infrastructure::repair::checks::{Read, faults, outline};

    fn read(text: &str, lists: &Lists<View>) -> Read {
        let repaired = repair::parse(&Java, lists, text.to_owned()).expect("parses");
        Read {
            tree: outline(repaired.tree.root_node()),
            failed: repaired.failure.is_some(),
            applied: repaired.applied.iter().map(|applied| applied.name).collect(),
        }
    }

    #[test]
    fn every_repair_of_java_has_an_example_that_needs_it() {
        assert_eq!(faults(Java.name(), &LISTS, read), Vec::<String>::new());
    }

    #[test]
    fn the_forms_of_one_pattern_are_read_together() {
        for label in [
            "o instanceof a.P(final int x)",
            "o instanceof a.P(b.Q(final var x), c.R(var y))",
            "o instanceof Pair(a.P(final int x), b.Q(_))",
        ] {
            let text = format!("class C {{ void m(Object o) {{ if ({label}) {{}} }} }}");
            assert_eq!(parse(text.clone()).expect("parses").failure, None, "{text}");
        }
        // A label of several patterns declares no binding (JLS 14.11.1), so each name is `_`.
        for label in ["a.P(final int x)", "a.P(), b.Q()", "a.P(_), b.Q(final var _)"] {
            let text = format!("class C {{ void m(Object o) {{ switch (o) {{ case {label} -> f(); }} }} }}");
            assert_eq!(parse(text.clone()).expect("parses").failure, None, "{text}");
        }
    }

    /// A file of a class with `count` methods, each `method` with its number.
    fn class_of(count: usize, method: impl Fn(usize) -> String) -> String {
        format!("class C {{\n{}}}\n", (0..count).map(method).collect::<String>())
    }

    #[test]
    fn many_places_of_one_form_are_read() {
        let text = class_of(300, |n| {
            format!("void m{n}(Object o) {{ if (o instanceof a.P{n}(int x)) {{ use(x); }} }}\n")
        });
        assert_eq!(parse(text).expect("parses").failure, None);
    }

    #[test]
    fn many_places_of_two_alternating_forms_are_read() {
        let text = class_of(150, |n| {
            format!(
                "void m{n}(Object o) {{ switch (o) {{ case final String s{n} -> use(s{n}); default -> use(0); }} }}\n\
                 void v{n}(String @Nullable ... values) {{ }}\n"
            )
        });
        assert_eq!(parse(text).expect("parses").failure, None);
    }
}
