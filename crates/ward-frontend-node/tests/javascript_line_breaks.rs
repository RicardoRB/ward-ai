//! Valid JavaScript and TypeScript that ends a statement or a class field at a line break, or that
//! breaks the line inside `export default` (#1396). Each form is compared with the same code
//! written with a `;`, or on one line, which the grammars read without a repair.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};

/// The trees of `text` as JavaScript, TypeScript and TSX.
fn trees(text: &str) -> [SyntaxNode; 3] {
    [JavaScriptFrontend::shape_text(text), TypeScriptFrontend::shape_text(text, false), TypeScriptFrontend::shape_text(text, true)]
        .map(|tree| tree.unwrap_or_else(|at| panic!("syntax error at {at:?} in:\n{text}")))
}

/// The kind and text of every node below `node`, without the `;` tokens, the empty ends of
/// statements and the comments.
fn outline(node: &SyntaxNode, out: &mut Vec<String>) {
    if ["';'", "eos", "comment"].contains(&node.kind.as_str()) {
        return;
    }
    out.push(format!("{} {}", node.kind, node.fields.get("text").map_or("", String::as_str)));
    node.children.iter().for_each(|child| outline(child, out));
}

fn assert_same_code(text: &str, plain: &str) {
    for (tree, expected) in trees(text).iter().zip(&trees(plain)) {
        let (mut found, mut wanted) = (Vec::new(), Vec::new());
        outline(tree, &mut found);
        outline(expected, &mut wanted);
        assert_eq!(found, wanted, "in:\n{text}");
    }
}

fn spans(node: &SyntaxNode, kind: &str, out: &mut Vec<(usize, usize, usize, usize)>) {
    if node.kind == kind {
        let span = node.span;
        out.push((span.start_line(), span.start_column(), span.end_line(), span.end_column()));
    }
    node.children.iter().for_each(|child| spans(child, kind, out));
}

/// The lines that tree-sitter joins to the line before.
const NEXT_LINES: [&str; 6] = ["[4, 5].forEach(run);", "(1);", "/4/g.test(a);", "`x`;", "+a;", "-a;"];

#[test]
fn a_module_declaration_ends_at_the_line_break() {
    let declarations = ["export {}", "export { a }", "export { a } from \"m\"", "export * from 'm'", "import 'm'", "import a from \"m\""];
    for declaration in declarations {
        for next in NEXT_LINES {
            assert_same_code(&format!("{declaration}\n{next}\n"), &format!("{declaration};\n{next}\n"));
        }
    }
}

#[test]
fn a_variable_without_a_value_ends_at_the_line_break() {
    for declaration in ["let a", "var a, b", "let a = f(1, 2), b", "let a = 1,\n  b"] {
        for next in NEXT_LINES {
            assert_same_code(&format!("{declaration}\n{next}\n"), &format!("{declaration};\n{next}\n"));
        }
    }
}

#[test]
fn an_arrow_function_with_a_block_ends_a_class_field() {
    let fields = ["static a = b ? 1 : () => {}", "a = async () => { run({}); }", "a", "#a", "static a"];
    for field in fields {
        for method in ["[\"n\"]() {}", "[n](a,\n  b) { return 1; }", "*n() {}", "* [n]() {}"] {
            assert_same_code(&format!("class A {{\n  {field}\n  {method}\n}}\n"), &format!("class A {{\n  {field};\n  {method}\n}}\n"));
        }
    }
}

#[test]
fn an_arrow_function_with_a_block_ends_a_statement() {
    assert_same_code("a = () => {}\n/4/.test(b);\n", "a = () => {};\n/4/.test(b);\n");
}

#[test]
fn a_line_break_or_a_comment_may_stand_inside_export_default() {
    let gaps = ["\n", "\r\n", "\n\n  ", " // note\n", "\n// note: café */ x\n", " /* a\n b */\n", "\n// one\n/* two */ // three\n"];
    for gap in gaps {
        for value in ["read();", "function f() {}", "class A {}"] {
            assert_same_code(&format!("export{gap}default {value}\n"), &format!("export default {value}\n"));
            assert_same_code(&format!("export{gap}default\n{value}\n"), &format!("export default {value}\n"));
        }
    }
}

#[test]
fn the_comments_and_the_positions_of_the_source_stay() {
    for tree in trees("export\n// note\ndefault read();\nlet a // last\n[4].b;\n") {
        let mut comments = Vec::new();
        spans(&tree, "comment", &mut comments);
        assert_eq!(comments, [(2, 1, 2, 7), (4, 7, 4, 13)]);
        let mut brackets = Vec::new();
        spans(&tree, "'['", &mut brackets);
        assert_eq!(brackets.first().map(|at| (at.0, at.1)), Some((5, 1)));
    }
}

#[test]
fn a_line_that_goes_on_stays_one_expression() {
    // The first line fails without a repair, so the rest is read with the repairs on.
    let broken = "export {}\n/4/g.test(a);\n";
    let fixed = "export {};\n/4/g.test(a);\n";
    let lines = [
        "let a = b\n[4].c;", "let a = b, c = d\n(1);", "f(a, b\n[4]);", "a\n[b](function () {\n});", "a = {}\n[4];",
        "class A {\n  static\n  [n]() {}\n  get\n  [m]() { return 1; }\n}", "let a = 1\nf, b\n[4];",
    ];
    for line in lines {
        assert_same_code(&format!("{broken}{line}\n"), &format!("{fixed}{line}\n"));
    }
}

#[test]
fn the_word_export_in_a_comment_or_a_template_does_not_join_the_next_line() {
    let text = "switch (a) {\n  // export\n  default:\n    b(`export\ndefault`);\n}\n";
    for tree in trees(text) {
        let mut clauses = Vec::new();
        spans(&tree, "defaultClause", &mut clauses);
        assert_eq!(clauses.first().map(|at| (at.0, at.1)), Some((3, 3)));
    }
}

#[test]
fn a_broken_file_still_has_a_syntax_error() {
    for text in ["export { a\n[4].b;\n", "class A {\n  a = () => {\n  [n]() {}\n}\n"] {
        assert!(JavaScriptFrontend::shape_text(text).is_err(), "no syntax error in:\n{text}");
        assert!(TypeScriptFrontend::shape_text(text, false).is_err(), "no syntax error in:\n{text}");
    }
}
