//! The loop with a small language on tree-sitter-rust, whose forms are words of the text.

use super::checks::{Read, faults, outline};
use super::{Edit, Failure, Grammar, Lists, ParseText, Repair, Repaired, Tokens, parse};
use std::cell::Cell;
use tree_sitter::{Language, Node, Parser, Tree};

/// The words and single signs of a text.
struct Words {
    text: String,
    at: Vec<(usize, usize)>,
}

impl Words {
    fn word(&self, i: usize) -> &str {
        self.at.get(i).map_or("", |&(start, end)| &self.text[start..end])
    }

    fn overwrite(&self, i: usize, replacement: &str) -> Vec<Edit> {
        let (start, end) = self.at[i];
        vec![Edit { range: start..end, replacement: replacement.to_owned() }]
    }
}

impl Tokens for Words {
    fn count(&self) -> usize {
        self.at.len()
    }

    fn start(&self, index: usize) -> usize {
        self.at[index].0
    }

    fn sign(&self, index: usize) -> u64 {
        self.word(index).bytes().fold(0, |sum, byte| sum.wrapping_mul(31).wrapping_add(u64::from(byte)))
    }
}

/// Counts the parses the loop judges.
#[derive(Default)]
struct Toy {
    judged: Cell<usize>,
}

impl Grammar for Toy {
    type Tokens = Words;

    fn name(&self) -> &'static str {
        "toy"
    }

    fn language(&self) -> Language {
        tree_sitter_rust::LANGUAGE.into()
    }

    fn lex(&self, text: &str) -> Words {
        let mut at: Vec<(usize, usize)> = Vec::new();
        let word = |c: char| c.is_alphanumeric() || c == '_';
        for (i, c) in text.char_indices().filter(|(_, c)| !c.is_whitespace()) {
            match at.last_mut() {
                Some(last) if word(c) && last.1 == i && text[last.0..].starts_with(word) => last.1 += c.len_utf8(),
                _ => at.push((i, i + c.len_utf8())),
            }
        }
        Words { text: text.to_owned(), at }
    }

    fn may_rewrite(&self, _: &str) -> bool {
        true
    }

    fn failure(&self, _: &mut Parser, tree: &Tree, _: &Words, _: &ParseText) -> Option<Failure> {
        self.judged.set(self.judged.get() + 1);
        let error = error_node(tree.root_node())?;
        let (start, end) = (error.start_byte(), error.end_byte());
        Some(Failure { start, end, rejected: start })
    }
}

fn error_node(node: Node) -> Option<Node> {
    if node.is_error() || node.is_missing() {
        return Some(node);
    }
    let mut cursor = node.walk();
    let children: Vec<Node> = node.children(&mut cursor).filter(Node::has_error).collect();
    children.into_iter().find_map(error_node)
}

/// `one @ two` is written `one + two`.
fn at_sign(words: &Words, i: usize) -> Vec<Edit> {
    if words.word(i) == "@" && words.word(i + 1) != "[" { words.overwrite(i, "+") } else { Vec::new() }
}

/// `unless` is written `while `.
fn unless(words: &Words, i: usize) -> Vec<Edit> {
    if words.word(i) == "unless" { words.overwrite(i, "while ") } else { Vec::new() }
}

/// A repair that never helps.
fn useless(words: &Words, i: usize) -> Vec<Edit> {
    if words.word(i) == "@" { words.overwrite(i, "#") } else { Vec::new() }
}

/// A `;` between two numbers, where the source has no room for it.
fn semicolon(words: &Words, i: usize) -> Vec<Edit> {
    let number = |i: usize| words.word(i).starts_with(|c: char| c.is_ascii_digit());
    if !(number(i) && number(i + 1)) {
        return Vec::new();
    }
    let end = words.at[i].1;
    vec![Edit { range: end..end, replacement: ";".to_owned() }]
}

const AT_SIGN: Repair<Words> = Repair { name: "at-sign", example: "fn f() { a @ b; }", edits: at_sign };
const UNLESS: Repair<Words> = Repair { name: "unless", example: "fn f() { unless x {} }", edits: unless };
const USELESS: Repair<Words> = Repair { name: "useless", example: "fn f() { a @ b; }", edits: useless };
const SEMICOLON: Repair<Words> =
    Repair { name: "semicolon", example: "fn f() { let x = 1 2; }", edits: semicolon };

fn repaired(repairs: &[Repair<Words>], text: &str) -> Repaired {
    parse(&Toy::default(), &Lists { rewrites: &[], repairs }, text.to_owned()).expect("parses")
}

fn names(repaired: &Repaired) -> Vec<&'static str> {
    repaired.applied.iter().map(|applied| applied.name).collect()
}

#[test]
fn an_edit_that_does_not_move_the_error_is_undone_before_the_next_repair() {
    let out = repaired(&[USELESS, AT_SIGN], "fn f() { a @ b; }");
    assert_eq!(out.failure, None);
    assert_eq!(out.text, "fn f() { a + b; }");
    assert_eq!(names(&out), ["at-sign"]);
}

#[test]
fn a_file_with_nothing_that_helps_keeps_its_text_and_its_failure() {
    let out = repaired(&[USELESS], "fn f() { a @ b; }");
    assert_eq!(out.text, "fn f() { a @ b; }");
    assert!(out.failure.is_some());
    assert!(out.applied.is_empty());
}

#[test]
fn two_forms_of_different_repairs_are_read_in_one_file() {
    let out = repaired(&[AT_SIGN, UNLESS], "fn f() { a @ b; }\nfn g() { unless x {} }\n");
    assert_eq!(out.failure, None);
    assert_eq!(names(&out), ["at-sign", "unless"]);
}

#[test]
fn an_insertion_leaves_the_offsets_of_the_source() {
    let text = "fn f() {\n    let x = 1 2;\n}\nfn g() { a @ b; }\n";
    let out = repaired(&[SEMICOLON, AT_SIGN], text);
    assert_eq!(out.failure, None);
    assert_eq!(out.text.len(), text.len());
    let root = out.tree.root_node();
    assert_eq!(root.end_byte(), text.len());
    let last = root.named_child(1).expect("the second function");
    assert_eq!(last.start_byte(), text.find("fn g").expect("g"));
    assert_eq!(last.start_position().row, 3);
    let number = root.descendant_for_byte_range(text.find('2').expect("2"), text.find('2').expect("2") + 1);
    assert_eq!(number.expect("a node").kind(), "integer_literal");
}

#[test]
fn many_places_with_the_same_error_are_read_with_a_few_parses() {
    let toy = Toy::default();
    let text = "fn f() { a @ b; }\n".repeat(400);
    let lists = Lists { rewrites: &[], repairs: &[USELESS, AT_SIGN] };
    let out = parse(&toy, &lists, text).expect("parses");
    assert_eq!(out.failure, None);
    assert_eq!(out.applied.len(), 400);
    assert!(toy.judged.get() <= 8, "judged {} parses", toy.judged.get());
}

#[test]
fn many_places_whose_errors_differ_are_still_all_read() {
    let text: String = (0..40).map(|n| format!("fn f() {{ a{} @ b; }}\n", " + a".repeat(n))).collect();
    let out = repaired(&[AT_SIGN], &text);
    assert_eq!(out.failure, None);
    assert_eq!(out.applied.len(), 40);
}

#[test]
fn a_broken_file_is_given_up_after_a_bounded_number_of_attempts() {
    let toy = Toy::default();
    let text = format!("fn f() {{ {} }}", "@ ".repeat(200));
    let lists = Lists { rewrites: &[], repairs: &[USELESS] };
    let out = parse(&toy, &lists, text.clone()).expect("parses");
    assert!(out.failure.is_some());
    assert_eq!(out.text, text);
    assert!(toy.judged.get() <= 8, "judged {} parses", toy.judged.get());
}

#[test]
fn a_valid_line_with_the_shape_of_a_form_away_from_the_error_is_not_edited() {
    let filler = "fn g() {}\n".repeat(40);
    let text = format!("fn f() {{ let unless = 1; }}\n{filler}fn h() {{ a @ b; }}\n");
    let out = repaired(&[UNLESS, AT_SIGN], &text);
    assert_eq!(out.failure, None);
    assert_eq!(out.text, text.replace('@', "+"));
}

#[test]
fn a_rewrite_is_applied_everywhere_before_the_first_parse() {
    let lists = Lists { rewrites: &[AT_SIGN], repairs: &[] };
    let out = parse(&Toy::default(), &lists, "fn f() { a @ b; c @ d; }".to_owned()).expect("parses");
    assert_eq!(out.text, "fn f() { a + b; c + d; }");
    assert!(out.applied.is_empty());
}

fn read(text: &str, lists: &Lists<Words>) -> Read {
    let out = parse(&Toy::default(), lists, text.to_owned()).expect("parses");
    let applied = names(&out);
    Read { tree: outline(out.tree.root_node()), failed: out.failure.is_some(), applied }
}

#[test]
fn the_checks_accept_repairs_whose_examples_need_them() {
    let lists = Lists { rewrites: &[], repairs: &[AT_SIGN, UNLESS, SEMICOLON] };
    assert_eq!(faults("toy", &lists, read), Vec::<String>::new());
}

#[test]
fn the_checks_name_the_language_and_the_repair_of_each_fault() {
    let empty = Repair { name: "empty", example: "", edits: at_sign };
    let valid = Repair { name: "valid", example: "fn f() {}", edits: at_sign };
    let twice = Repair { name: "unless", example: "fn f() { unless x {} }", edits: unless };
    let same = Repair { name: "same-tree", example: "fn f() {}", edits: at_sign };
    let repairs = [empty, valid, UNLESS, twice];
    let found = faults("toy", &Lists { rewrites: &[same], repairs: &repairs }, read);
    for expected in [
        "toy repair `empty` has no example",
        "toy repair `valid` has an example that is read without it",
        "toy repair `unless` has the name of another one",
        "toy repair `same-tree` has an example that gives the same tree without it",
    ] {
        assert!(found.iter().any(|fault| fault == expected), "no `{expected}` in {found:?}");
    }
}

/// `one @ 2` is written `one + 2`; before an odd number the edit helps nothing.
fn at_sign_before_an_even_number(words: &Words, i: usize) -> Vec<Edit> {
    if words.word(i) != "@" {
        return Vec::new();
    }
    let even = words.word(i + 1).parse::<u32>().is_ok_and(|number| number % 2 == 0);
    words.overwrite(i, if even { "+" } else { "#" })
}

const EVEN: Repair<Words> = Repair { name: "even", example: "fn f() { a @ 2; }", edits: at_sign_before_an_even_number };

#[test]
fn many_insertions_are_read_with_a_few_parses_and_move_no_node() {
    let toy = Toy::default();
    let text = "fn f() {\n    let x = 1 2;\n}\n".repeat(400);
    let lists = Lists { rewrites: &[], repairs: &[SEMICOLON] };
    let out = parse(&toy, &lists, text.clone()).expect("parses");
    assert_eq!(out.failure, None);
    assert_eq!(out.text, text);
    assert_eq!(out.applied.len(), 400);
    assert!(toy.judged.get() <= 8, "judged {} parses", toy.judged.get());
    let last = out.tree.root_node().named_child(399).expect("the last function");
    assert_eq!(last.start_byte(), text.rfind("fn f").expect("f"));
    assert_eq!(last.start_position().row, 399 * 3);
    assert_eq!(last.end_byte(), text.len() - 1);
}

#[test]
fn a_batch_with_a_place_that_does_not_help_is_not_kept() {
    let text = "fn f() { a @ 2; }\nfn g() { a @ 4; }\nfn h() { a @ 3; }\n";
    let out = repaired(&[EVEN], text);
    assert!(out.failure.is_some());
    assert_eq!(out.applied.len(), 2);
    assert_eq!(out.text, text.replace("@ 2", "+ 2").replace("@ 4", "+ 4"));
}

#[test]
fn a_look_alike_in_valid_code_after_a_repaired_error_is_not_edited() {
    let text = "fn f() { a @ b; }\nfn g() { a @ b; }\nfn h() { m!(a @ b); }\n";
    let out = repaired(&[AT_SIGN], text);
    assert_eq!(out.failure, None);
    assert_eq!(out.text, "fn f() { a + b; }\nfn g() { a + b; }\nfn h() { m!(a @ b); }\n");
    assert_eq!(names(&out), ["at-sign", "at-sign"]);
}

#[test]
fn a_look_alike_whose_edit_breaks_valid_code_is_taken_back() {
    let text = "fn f() { unless x {} }\nfn g() { unless y {} }\nfn h() { let unless = 1; }\n";
    let out = repaired(&[UNLESS], text);
    assert_eq!(out.failure, None);
    assert_eq!(out.text, text.replace("unless x", "while  x").replace("unless y", "while  y"));
    assert_eq!(out.applied.len(), 2);
}

#[test]
fn two_forms_that_alternate_are_read_with_a_few_parses() {
    let toy = Toy::default();
    let text = "fn f() { a @ b; }\nfn g() { unless x {} }\n".repeat(200);
    let lists = Lists { rewrites: &[], repairs: &[AT_SIGN, UNLESS] };
    let out = parse(&toy, &lists, text).expect("parses");
    assert_eq!(out.failure, None);
    assert_eq!(out.applied.len(), 400);
    assert!(toy.judged.get() <= 16, "judged {} parses", toy.judged.get());
}
