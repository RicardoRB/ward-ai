//! The tree of the Java lambda parameters, catch parameters, colon switch labels and the end of the
//! file, node by node with spans.

#[path = "../../ward-frontend-core/tests/support/dump.rs"]
mod common;

use common::dump;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;

fn parse(text: &str) -> SyntaxNode {
    let unit = SourceUnit::new("m.java", AnalysisLanguage::Java, text).unwrap();
    let parsed = JavaFrontend.parse(&unit);
    assert!(parsed.diagnostics.is_empty(), "{text}");
    parsed.tree
}

fn nodes_of<'a>(node: &'a SyntaxNode, kind: &str, out: &mut Vec<&'a SyntaxNode>) {
    if node.kind == kind {
        out.push(node);
    }
    node.children.iter().for_each(|child| nodes_of(child, kind, out));
}

/// The dump of every node of `kind` in `text`, in document order.
fn dumps_of(text: &str, kind: &str) -> Vec<String> {
    let tree = parse(text);
    let mut found = Vec::new();
    nodes_of(&tree, kind, &mut found);
    found
        .into_iter()
        .map(|node| {
            let mut out = String::new();
            dump(node, 0, &mut out);
            out
        })
        .collect()
}

/// Dump lines joined as `dump` writes them.
fn lines(rows: &[&str]) -> String {
    rows.iter().map(|row| format!("{row}\n")).collect()
}

fn in_method(body: &str) -> String {
    format!("class A {{ int f(int x) {{\n{body}\n}} }}\n")
}

#[test]
fn a_lambda_of_var_parameters_lists_each_parameter_comma_and_modifier() {
    let text = in_method(" g((var a, final var b) -> a);");
    let lists = dumps_of(&text, "lambdaLVTIList");
    assert_eq!(lists.len(), 1);
    assert_eq!(
        lists[0],
        lines(&[
            "lambdaLVTIList 2:5-2:22",
            "  lambdaLVTIParameter 2:5-2:9",
            "    'var' 2:5-2:7",
            "    identifier 2:9-2:9",
            "      IDENTIFIER 2:9-2:9",
            "  ',' 2:10-2:10",
            "  lambdaLVTIParameter 2:12-2:22",
            "    variableModifier 2:12-2:16",
            "      'final' 2:12-2:16",
            "    'var' 2:18-2:20",
            "    identifier 2:22-2:22",
            "      IDENTIFIER 2:22-2:22",
        ])
    );
}

#[test]
fn a_lambda_of_inferred_parameters_has_an_identifier_for_each_name() {
    let text = in_method(" g((a, b) -> a);");
    let lambdas = dumps_of(&text, "lambdaParameters");
    assert_eq!(lambdas.len(), 1);
    assert_eq!(
        lambdas[0],
        lines(&[
            "lambdaParameters 2:4-2:9",
            "  '(' 2:4-2:4",
            "  identifier 2:5-2:5",
            "    IDENTIFIER 2:5-2:5",
            "  ',' 2:6-2:6",
            "  identifier 2:8-2:8",
            "    IDENTIFIER 2:8-2:8",
            "  ')' 2:9-2:9",
        ])
    );
}

#[test]
fn a_catch_parameter_keeps_its_modifiers_types_and_dimensions() {
    let text = in_method(" try { } catch (@Ann final IOException | RuntimeException e[]) { }");
    let catches = dumps_of(&text, "catchClause");
    assert_eq!(catches.len(), 1);
    assert_eq!(
        catches[0],
        lines(&[
            "catchClause 2:10-2:66",
            "  'catch' 2:10-2:14",
            "  '(' 2:16-2:16",
            "  variableModifier 2:17-2:20",
            "    annotation 2:17-2:20",
            "      '@' 2:17-2:17",
            "      qualifiedName 2:18-2:20",
            "        identifier 2:18-2:20",
            "          IDENTIFIER 2:18-2:20",
            "  variableModifier 2:22-2:26",
            "    'final' 2:22-2:26",
            "  catchType 2:28-2:57",
            "    qualifiedName 2:28-2:38",
            "      identifier 2:28-2:38",
            "        IDENTIFIER 2:28-2:38",
            "    '|' 2:40-2:40",
            "    qualifiedName 2:42-2:57",
            "      identifier 2:42-2:57",
            "        IDENTIFIER 2:42-2:57",
            "  identifier 2:59-2:59",
            "    IDENTIFIER 2:59-2:59",
            "  '[' 2:60-2:60",
            "  ']' 2:61-2:61",
            "  ')' 2:62-2:62",
            "  block 2:64-2:66",
            "    '{' 2:64-2:64",
            "    '}' 2:66-2:66",
        ])
    );
}

#[test]
fn colon_labels_without_statements_have_an_empty_outcome_on_the_next_token() {
    let text = in_method(" int y = switch (x) { case 1: case 2: yield 3; };\n int z = switch (x) { case 1: };");
    let outcomes = dumps_of(&text, "switchRuleOutcome");
    assert_eq!(outcomes.len(), 3, "{outcomes:?}");
    assert_eq!(outcomes[0], lines(&["switchRuleOutcome 2:31-2:34"]));
    assert_eq!(
        outcomes[1],
        lines(&[
            "switchRuleOutcome 2:39-2:46",
            "  blockStatement 2:39-2:46",
            "    statement 2:39-2:46",
            "      'yield' 2:39-2:43",
            "      expression 2:45-2:45",
            "        primary 2:45-2:45",
            "          literal 2:45-2:45",
            "            integerLiteral 2:45-2:45",
            "              DECIMAL_LITERAL 2:45-2:45",
            "      ';' 2:46-2:46",
        ])
    );
    assert_eq!(outcomes[2], lines(&["switchRuleOutcome 3:31-3:31"]));
}

#[test]
fn the_end_of_file_token_is_empty_and_sits_at_the_end_of_the_text() {
    let text = "class A { }\n// \u{e9}";
    let tree = parse(text);
    let span = tree.children.last().expect("the end of the file").span;
    assert_eq!(span.start_offset(), span.end_offset());
    assert_eq!(span.start_offset(), text.chars().count());
}
