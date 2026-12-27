use super::*;
use crate::infrastructure::measure::syntax::{CSHARP, ECMA, JAVA, PYTHON, RUST};

/// The piece before and the piece after the first cut whose rest starts with `after`.
fn pieces_at(text: &str, syntax: Syntax, after: &str) -> (String, String) {
    let mut scanner = Scanner::new(text, syntax);
    while let Some(cut) = scanner.next_cut() {
        if text[cut.resume..].trim_start().starts_with(after) {
            let context = scanner.context(cut.rank);
            let before = Context::default().around(&text[..cut.end], &context);
            let rest = context.around(&text[cut.resume..], &Context::default());
            return (before, rest);
        }
    }
    panic!("no cut before {after}");
}

#[test]
fn a_piece_is_closed_and_the_next_one_opens_with_the_heads_of_its_brackets() {
    let (before, rest) = pieces_at("class A { void m() { f(); g(); } }", JAVA, "g()");
    assert_eq!(before, "class A { void m() { f();\n}}");
    assert_eq!(rest, "class A {void m() { g(); } }\n");
}

#[test]
fn a_head_leaves_out_the_blocks_closed_before_it_in_its_statement() {
    let (_, rest) = pieces_at("void m() { if (a) { x(); } else { y(); z(); } }", JAVA, "z()");
    assert!(rest.starts_with("void m() {if (a) {} else {"), "{rest}");
}

#[test]
fn a_piece_cut_at_an_operator_repeats_the_statement_up_to_its_value_and_ends_it() {
    let (before, rest) = pieces_at("const X: i32 = a + b;", RUST, "b");
    assert_eq!(before, "const X: i32 = a \n;");
    assert_eq!(rest, "const X: i32 =  b;\n");
}

#[test]
fn a_block_that_cannot_stand_alone_is_given_what_it_needs() {
    let (before, _) = pieces_at("try { a(); b(); } catch (E e) {}", JAVA, "b()");
    assert!(before.ends_with("\n}finally{}"), "{before}");
    let (before, _) = pieces_at("@Module({ a: 1, b: 2 })\nclass A {}", ECMA, "b:");
    assert!(before.ends_with("}) class w{}"), "{before}");
}

#[test]
fn a_python_piece_opens_with_the_block_lines_around_it() {
    let text = "class A:\n    def m(self):\n        if x:\n            f()\n        else:\n            g()\n            h()\n";
    let (_, rest) = pieces_at(text, PYTHON, "h()");
    assert_eq!(rest, "class A:\n    def m(self):\n        if x:\n         pass\n        else:\n            h()\n\n");
}

#[test]
fn a_python_decorator_cut_inside_its_arguments_gets_a_function() {
    let (before, _) = pieces_at("@mark(1,\n    2)\ndef f():\n    pass\n", PYTHON, "2)");
    assert!(before.ends_with(")\ndef w():\n pass"), "{before}");
}

#[test]
fn a_conditional_block_stands_in_the_heads_of_the_pieces_inside_it() {
    let text = "class A {\n#if X\n void F() { a(); b(); }\n#endif\n}";
    let (before, rest) = pieces_at(text, CSHARP, "b()");
    assert!(before.ends_with("}\n#endif\n}"), "{before}");
    assert!(rest.starts_with("class A {\n#if X\nvoid F() {"), "{rest}");
}

#[test]
fn nothing_is_cut_inside_literals_and_comments() {
    let text = "f(\"a, b; {\", `${x}, y`, /[,;{]/, 1 /* , */ // , ;\n);";
    let mut scanner = Scanner::new(text, ECMA);
    let mut cuts = Vec::new();
    while let Some(cut) = scanner.next_cut() {
        cuts.push(text[cut.resume..].trim_start().chars().next());
    }
    assert!(!scanner.broken());
    // The three commas between the arguments, and the `;` after the call.
    assert_eq!(cuts, [Some('`'), Some('/'), Some('1'), None]);
}

#[test]
fn brackets_that_do_not_match_are_told() {
    let mut scanner = Scanner::new("f(a]; {", JAVA);
    while scanner.next_cut().is_some() {}
    assert!(scanner.broken());
}
