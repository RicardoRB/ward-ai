//! Valid C# that tree-sitter-c-sharp 0.24 rejects or reads wrongly, as the two lists of the shared
//! repair loop ([`ward_frontend_core::infrastructure::repair`]): the C# 13 `allows ref struct` anti-constraint,
//! C# 15 unions, arrays of tuple types, the empty interpolated string and the contextual keywords
//! used as names. A file is read
//! from the text that the preprocessor left.

use super::lexer::Tokens as Lexed;
use super::names::{DECLARED_NAMES, STATEMENT_NAMES, name_use};
use super::newer::{declaring_places, reads_as_a_method, tuple_array_as_name, union_as_class};
use ward_frontend_core::infrastructure::repair::{
    self, Edit, Failure, Grammar, Lists, ParseText, Repair, RepairExample, Repaired, Tokens, rejected_at, sign_of,
};
use tree_sitter::{Language, Node, Parser, Tree};

/// What tree-sitter-c-sharp reads wrongly without an error, and what it rejects although its token
/// can mean nothing else, so that it is written at every place before the first parse.
const REWRITES: [Repair<View>; 4] = [
    Repair {
        name: "union-of-names",
        example: "public union Pet(Cat, Dog);",
        edits: union_of_names,
    },
    Repair {
        name: "var-and-or",
        example: "class Vars { void M(int x) { var and = x; } }",
        edits: var_names,
    },
    Repair {
        name: "enclosed-name",
        example: "class Calls { void M() { F(await); } }",
        edits: enclosed_names,
    },
    Repair {
        name: "empty-interpolated-string",
        example: "class Empties { string M() => $\"\"; }",
        edits: empty_interpolated_string,
    },
];

/// What tree-sitter-c-sharp rejects.
const REPAIRS: [Repair<View>; 8] = [
    Repair {
        name: "allows-ref-struct",
        example: "class Ref<T> where T : allows ref struct { }",
        edits: allows_ref_struct,
    },
    Repair {
        name: "union",
        example: "union Named<T>(T, System.Collections.Generic.List<T>?) : IShape where T : class;",
        edits: union,
    },
    Repair {
        name: "tuple-array",
        example: "class Tuples { bool F(object o) => o is (int, string)[]; }",
        edits: tuple_array,
    },
    Repair {
        name: "statement-name",
        example: "class Partials { void M() { int partial = 0; partial = 1; } }",
        edits: statement_names,
    },
    Repair {
        name: "async-name",
        example: "class Asyncs { bool M(bool async) { return !async; } }",
        edits: async_names,
    },
    Repair {
        name: "await-name",
        example: "class Awaits { void M() { int await = 1; await = 2; } }",
        edits: await_names,
    },
    Repair {
        name: "discard-name",
        example: "class Discards { object Q(int[] xs) => from _ in xs select 1; }",
        edits: discard_names,
    },
    Repair {
        name: "declared-name",
        example: "class Declared { void M(int[] xs) { foreach (var with in xs) { } } }",
        edits: declared_names,
    },
];

/// The keywords that are names when they stand alone in parentheses.
const ENCLOSED_NAMES: [&str; 2] = ["async", "await"];

/// The two lists of C#.
const LISTS: Lists<'static, View> = Lists { rewrites: &REWRITES, repairs: &REPAIRS };

/// The tokens of a text, as the repairs read them.
struct View {
    tokens: Lexed,
    /// For each token, whether a type can be declared there.
    declaring: Vec<bool>,
}

impl View {
    fn of(text: &str) -> Self {
        let tokens = Lexed::of(text);
        let declaring = declaring_places(&tokens);
        Self { tokens, declaring }
    }
}

impl Tokens for View {
    fn count(&self) -> usize {
        self.tokens.count()
    }

    fn start(&self, index: usize) -> usize {
        self.tokens.span(index).0
    }

    fn sign(&self, index: usize) -> u64 {
        sign_of(|i| self.tokens.at(i), self.tokens.count(), index)
    }
}

/// C# on the repair loop.
struct CSharp;

impl Grammar for CSharp {
    type Tokens = View;

    fn name(&self) -> &'static str {
        "csharp"
    }

    fn language(&self) -> Language {
        tree_sitter_c_sharp::LANGUAGE.into()
    }

    fn lex(&self, text: &str) -> View {
        View::of(text)
    }

    fn may_rewrite(&self, text: &str) -> bool {
        text.contains("union") || text.contains("$\"\"") || declares_after_var(text) || ENCLOSED_NAMES.iter().any(|word| encloses(text, word))
    }

    /// The first token that is not accepted measures the progress: tree-sitter's `ERROR` starts
    /// at the construct it gave up on, which can hold several forms to repair. The failure starts
    /// with the error node of that token, so that other places of a repair are found by it.
    fn failure(&self, parser: &mut Parser, tree: &Tree, _: &View, parsed: &ParseText) -> Option<Failure> {
        if !tree.root_node().has_error() {
            return None;
        }
        let rejected = rejected_at(parser, parsed.whole, parsed.tree);
        let start = error_start(tree.root_node(), rejected).unwrap_or(rejected);
        Some(Failure { start, end: rejected, rejected })
    }
}

/// The start of the last node with an error of its own that starts at byte `at` or before it.
fn error_start(root: Node, at: usize) -> Option<usize> {
    let mut cursor = root.walk();
    let mut pending = vec![root];
    let mut found = None;
    while let Some(node) = pending.pop() {
        if node.start_byte() > at {
            continue;
        }
        if node.is_error() || node.is_missing() {
            found = found.max(Some(node.start_byte()));
        } else if node.has_error() {
            let first = pending.len();
            pending.extend(node.children(&mut cursor));
            // A token that is missing inside a node has no node of its own.
            if !pending[first..].iter().any(Node::has_error) {
                found = found.max(Some(node.start_byte()));
            }
        }
    }
    found
}

/// The tree of the prepared `text`, rewritten and repaired where tree-sitter-c-sharp cannot read
/// valid C#. A file that still fails names the first token it could not accept.
pub(super) fn parse(text: String) -> Option<Repaired> {
    repair::parse(&CSharp, &LISTS, text)
}

/// The examples of the rewrites and repairs of C#.
pub(crate) fn repair_examples() -> Vec<RepairExample> {
    REWRITES
        .iter()
        .chain(&REPAIRS)
        .map(|repair| RepairExample { language: CSharp.name(), repair: repair.name, text: repair.example })
        .collect()
}

fn union_of_names(view: &View, i: usize) -> Vec<Edit> {
    if view.declaring[i] && reads_as_a_method(&view.tokens, i) {
        union_as_class(&view.tokens, i)
    } else {
        Vec::new()
    }
}

/// A variable named `and` or `or` that `var` declares: the grammar reads `var` there as a type of
/// that name, without an error.
fn var_names(view: &View, i: usize) -> Vec<Edit> {
    let tokens = &view.tokens;
    let declared = i > 0 && tokens.at(i - 1) == "var" && tokens.at(i + 1) == "=";
    if declared { use_of(view, i, &["and", "or"]) } else { Vec::new() }
}

/// Whether `and` or `or` follows a `var` in `text`.
fn declares_after_var(text: &str) -> bool {
    text.match_indices("var").any(|(at, var)| {
        let next = text[at + var.len()..].trim_start();
        next.starts_with("and") || next.starts_with("or")
    })
}

/// `async` or `await` alone in parentheses, which is never the keyword: the grammar reads the
/// statement `F(await);` as the declaration of a variable, without an error.
fn enclosed_names(view: &View, i: usize) -> Vec<Edit> {
    let tokens = &view.tokens;
    let enclosed = i > 0 && tokens.at(i - 1) == "(" && tokens.at(i + 1) == ")";
    if enclosed { use_of(view, i, &ENCLOSED_NAMES) } else { Vec::new() }
}

/// Whether `word` stands alone in parentheses somewhere in `text`.
fn encloses(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, word)| {
        text[..at].trim_end().ends_with('(') && text[at + word.len()..].trim_start().starts_with(')')
    })
}

fn union(view: &View, i: usize) -> Vec<Edit> {
    union_as_class(&view.tokens, i)
}

fn tuple_array(view: &View, i: usize) -> Vec<Edit> {
    tuple_array_as_name(&view.tokens, i)
}

/// The empty interpolated string `$""` at token `i`, written as an empty string behind a space.
/// The builder reads the `$` in the source and builds the interpolated string.
fn empty_interpolated_string(view: &View, i: usize) -> Vec<Edit> {
    if view.tokens.at(i) != "$\"\"" {
        return Vec::new();
    }
    let (start, end) = view.tokens.span(i);
    // `$""u8` is no C#, and ` ""u8` is: it stays an error.
    if view.tokens.text()[end..].starts_with(['u', 'U']) {
        return Vec::new();
    }
    vec![Edit { range: start..end, replacement: " \"\"".to_owned() }]
}

/// Token `i` written as a name, when it is one of `words` and stands as one. Only that place:
/// the loop asks for the places near an error, and the batch for those that look like them.
fn use_of(view: &View, i: usize, words: &[&str]) -> Vec<Edit> {
    if !words.contains(&view.tokens.at(i)) {
        return Vec::new();
    }
    name_use(&view.tokens, i).into_iter().collect()
}

fn statement_names(view: &View, i: usize) -> Vec<Edit> {
    use_of(view, i, &STATEMENT_NAMES)
}

fn async_names(view: &View, i: usize) -> Vec<Edit> {
    use_of(view, i, &["async"])
}

fn await_names(view: &View, i: usize) -> Vec<Edit> {
    use_of(view, i, &["await"])
}

fn discard_names(view: &View, i: usize) -> Vec<Edit> {
    use_of(view, i, &["_"])
}

fn declared_names(view: &View, i: usize) -> Vec<Edit> {
    use_of(view, i, &DECLARED_NAMES)
}

/// The words of the constraint `allows ref struct` at token `i`, joined by `_` into one
/// identifier of the same length.
fn allows_ref_struct(view: &View, i: usize) -> Vec<Edit> {
    let tokens = &view.tokens;
    if [tokens.at(i), tokens.at(i + 1), tokens.at(i + 2)] != ["allows", "ref", "struct"] {
        return Vec::new();
    }
    let range = tokens.span(i).0..tokens.span(i + 2).1;
    let written = &tokens.text()[range.clone()];
    let replacement: String = written.chars().map(|c| if c.is_whitespace() { '_' } else { c }).collect();
    let joined = replacement.len() == range.len() && !written.contains('/');
    if joined { vec![Edit { range, replacement }] } else { Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_frontend_core::infrastructure::repair::checks::{Read, faults, outline};

    fn read(text: &str, lists: &Lists<View>) -> Read {
        let repaired = repair::parse(&CSharp, lists, text.to_owned()).expect("parses");
        Read {
            tree: outline(repaired.tree.root_node()),
            failed: repaired.failure.is_some(),
            applied: repaired.applied.iter().map(|applied| applied.name).collect(),
        }
    }

    #[test]
    fn every_repair_of_csharp_has_an_example_that_needs_it() {
        assert_eq!(faults(CSharp.name(), &LISTS, read), Vec::<String>::new());
    }

    #[test]
    fn a_union_among_statements_is_left_as_it_reads() {
        let text = "class A { void M() { union Pet(Cat, Dog); } }";
        assert_eq!(parse(text.to_owned()).expect("parses").text, text);
    }

    #[test]
    fn an_error_without_a_node_of_its_own_is_reported_where_it_is() {
        let text = "using Microsoft.Dat=a.SqlClient;\nnamespace N;\n\nclass C { void M() { x.Run(); } }\n";
        let failure = parse(text.to_owned()).expect("parses").failure.expect("fails");
        assert_eq!(Some(failure.rejected), text.find('='));
    }

    #[test]
    fn a_repaired_name_leaves_the_same_word_of_another_method_as_written() {
        let repaired_method = "void M() { var with = 1; partial = 2; var b = async; }\n";
        let valid = "void N(object o, A a) { int and = 1; if (o is int and > 1 or < 0) { } var c = a with { X = and }; }\n\
            async Task K() => await F(async x => x);\n";
        let text = format!("partial class A {{\n{repaired_method}{valid}}}\n");
        let repaired = parse(text).expect("parses");
        assert_eq!(repaired.failure, None);
        assert!(repaired.text.contains("var With = 1; Partial = 2; var b = Async;"), "{}", repaired.text);
        assert!(repaired.text.contains(valid), "{}", repaired.text);
        assert!(repaired.text.starts_with("partial class A"), "{}", repaired.text);
    }

    #[test]
    fn many_places_of_one_form_are_read() {
        let method = |n: usize| format!("void M{n}() {{ int partial = 0; partial = {n}; }}\n");
        let text = format!("class A {{\n{}}}\n", (0..300).map(method).collect::<String>());
        assert_eq!(parse(text).expect("parses").failure, None);
    }

    #[test]
    fn many_places_of_two_alternating_forms_are_read() {
        let pair = |n: usize| {
            format!("void M{n}(bool async) {{ F(async); }}\nvoid T{n}(object o) {{ var a = o is (int, string)[]; }}\n")
        };
        let text = format!("class A {{\n{}}}\n", (0..150).map(pair).collect::<String>());
        assert_eq!(parse(text).expect("parses").failure, None);
    }

    #[test]
    fn a_broken_file_reports_the_error_and_not_a_form_before_it() {
        let (form, broken) = ("union Pet(A.B, C);\n", "class B { void M( }\n");
        let alone = parse(broken.to_owned()).expect("parses").failure.expect("fails");
        let repaired = parse(format!("{form}{broken}")).expect("parses").failure.expect("fails");
        assert_eq!(repaired.rejected, form.len() + alone.rejected);
    }
}
