//! The Python syntax fixtures give the tree of the Java `SpikeTreeDumpTest`, and a broken file
//! gives one syntax finding.

#[path = "../../ward-frontend-core/tests/support/dump.rs"]
mod common;
#[path = "../../ward-frontend-core/tests/support/leaves.rs"]
mod leaves;

use common::dump;
use leaves::collect;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::python::PythonFrontend;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

fn unit(text: &str) -> SourceUnit {
    SourceUnit::new("m.py", AnalysisLanguage::Python, text).unwrap()
}

#[test]
fn every_syntax_fixture_gives_the_java_tree() {
    let mut names: Vec<_> = fs::read_dir(root().join("fixtures/python"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 26);
    for name in names {
        let text = fs::read_to_string(root().join("fixtures/python").join(&name)).unwrap();
        let parsed = PythonFrontend.parse(&unit(&text));
        assert!(parsed.diagnostics.is_empty(), "{name}");
        let mut actual = String::new();
        dump(&parsed.tree, 0, &mut actual);
        let golden =
            fs::read_to_string(root().join("golden/python").join(format!("{name}.tree"))).unwrap();
        assert_eq!(actual, golden, "{name}");
    }
}

#[test]
fn a_token_carries_its_text() {
    let parsed = PythonFrontend.parse(&unit("x = 1\n"));
    let mut leaves = Vec::new();
    collect(&parsed.tree, &mut leaves);
    assert_eq!(leaves, ["x", "=", "1", "\n", "<EOF>"]);
}

#[test]
fn a_file_with_a_syntax_error_gives_one_finding_and_no_tree() {
    let parsed = PythonFrontend.parse(&unit("def f(x:\n    pass\n"));
    assert_eq!(parsed.diagnostics.len(), 1);
    let finding = &parsed.diagnostics[0];
    assert_eq!(finding.rule_id(), "syntax");
    assert_eq!(finding.file(), Some("m.py"));
    assert!(finding.line().is_some());
    assert!(parsed.tree.children.is_empty());
}

#[test]
fn a_nul_byte_does_not_stop_the_parse() {
    let parsed = PythonFrontend.parse(&unit("x = '\0'\ny = 2\n"));
    assert!(parsed.diagnostics.is_empty());
}

fn find(text: &str, kind: &str) -> Vec<SyntaxNode> {
    let parsed = PythonFrontend.parse(&unit(text));
    assert!(parsed.diagnostics.is_empty(), "{text}");
    let mut found = Vec::new();
    nodes_of(&parsed.tree, kind, &mut found);
    found
}

fn nodes_of(node: &SyntaxNode, kind: &str, out: &mut Vec<SyntaxNode>) {
    if node.kind == kind {
        out.push(node.clone());
    }
    for child in &node.children {
        nodes_of(child, kind, out);
    }
}

fn names_of(node: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    nodes_of(node, "NAME", &mut found);
    found.iter().map(|n| n.fields["text"].clone()).collect()
}

fn with_shape(text: &str) -> (Vec<String>, Vec<Vec<String>>) {
    let with = find(text, "with_stmt").remove(0);
    let direct = with.children.iter().map(|c| c.kind.to_string()).collect();
    let items = with
        .children
        .iter()
        .filter(|c| c.kind == "with_item")
        .map(names_of)
        .collect();
    (direct, items)
}

fn owned(words: &[&str]) -> Vec<String> {
    words.iter().map(ToString::to_string).collect()
}

#[test]
fn a_parenthesized_with_of_one_as_item_has_its_with_item() {
    let (direct, items) = with_shape("with (socket.socket() as probe):\n    pass\n");
    assert_eq!(direct, owned(&["'with'", "'('", "with_item", "')'", "':'", "block"]));
    assert_eq!(items, [owned(&["socket", "socket", "probe"])]);
}

#[test]
fn a_parenthesized_with_of_one_as_item_and_a_trailing_comma_has_its_with_item() {
    let (direct, items) = with_shape("with (a() as x,):\n    pass\n");
    assert_eq!(
        direct,
        owned(&["'with'", "'('", "with_item", "','", "')'", "':'", "block"])
    );
    assert_eq!(items, [owned(&["a", "x"])]);
}

#[test]
fn a_parenthesized_with_of_several_items_has_one_with_item_each() {
    let (direct, items) = with_shape("with (a() as x, b() as y, c()):\n    pass\n");
    assert_eq!(
        items,
        [owned(&["a", "x"]), owned(&["b", "y"]), owned(&["c"])]
    );
    assert_eq!(direct.iter().filter(|k| *k == "with_item").count(), 3);
}

#[test]
fn a_parenthesized_expression_as_the_context_manager_is_still_one_value() {
    let (direct, items) = with_shape("with (a) as b, c:\n    pass\n");
    assert_eq!(
        direct,
        owned(&["'with'", "with_item", "','", "with_item", "':'", "block"])
    );
    assert_eq!(items, [owned(&["a", "b"]), owned(&["c"])]);
}

#[test]
fn an_empty_tuple_as_the_context_manager_is_still_one_value() {
    let (direct, items) = with_shape("with ():\n    pass\n");
    assert_eq!(direct, owned(&["'with'", "with_item", "':'", "block"]));
    assert_eq!(items, [Vec::<String>::new()]);
}

#[test]
fn a_parenthesized_value_without_an_as_item_is_still_one_value() {
    let (direct, items) = with_shape("with (a):\n    pass\n");
    assert_eq!(direct, owned(&["'with'", "with_item", "':'", "block"]));
    assert_eq!(items, [owned(&["a"])]);
}

#[test]
fn an_f_string_with_prefixed_nested_and_triple_quoted_literals_is_one_string_token() {
    let shapes = [
        "f\"={x.rstrip(b'=').decode()}\"",
        "f'{x.rstrip(rb\"=\")}{y.strip(r\"x\")}'",
        "f\"{n / 1_000_000:.1f}M\"",
        "f\"{str(f'{key}={value}')}\"",
        "f\"{f\"{a}\" + b}\"",
        "f\"\"\"<div>{\"\".join(f'''<span class=\"{c}\">{t}</span>''' for c, t in rows)}</div>\"\"\"",
    ];
    for shape in shapes {
        let strings: Vec<String> = find(&format!("v = {shape}\n"), "STRING")
            .iter()
            .map(|n| n.fields["text"].clone())
            .collect();
        assert_eq!(strings, [shape]);
    }
}

#[test]
fn a_name_that_starts_with_await_is_a_name_and_an_await_is_a_keyword_token() {
    let plain = find("def f(call):\n    return call.await_args or awaitable\n", "'await'");
    assert!(plain.is_empty());
    let keyword = find("async def f(x):\n    return await x\n", "'await'");
    assert_eq!(keyword.len(), 1);
}

#[test]
fn a_type_parameter_default_parses_and_an_incomplete_one_does_not() {
    for text in [
        "class A[T: int = int]: ...\n",
        "def f[**P = []](): ...\n",
        "type Pair[*Ts = *tuple[int, str]] = tuple[*Ts]\n",
        "class A[\n    T: int\n    = int,  # why [\n    U = dict[\n        str, int\n    ],\n]: ...\n",
        "class A[T = f(a=1, b=[\"]\", '=']) if x == 1 else {\"k\": (y := 2)}]: ...\n",
        "def f[T = lambda a, b=1: a, U = lambda: {a: b}, V = int](): ...\n",
        "@d(x=1)\ndef f[T = int](): ...\n",
        "class A[T = int]:\n    def f[U = T](self): ...\n\n    class B[V = a.b.C]: ...\n\nclass C[W = A | None]: ...\n",
        "type = 3\ntype[x] = 1\nprint(type, type[int])\n",
    ] {
        assert!(PythonFrontend.parse(&unit(text)).diagnostics.is_empty(), "{text}");
    }
    for text in [
        "class A[T = ]: ...\n",
        "class A[= int]: ...\n",
        "class A[T, = int]: ...\n",
        "class A[T = a = b]: ...\n",
        "class A[T = a: int]: ...\n",
        "class A[T = *x]: ...\n",
        "class A[*Ts = **x]: ...\n",
        "class A[**P = *x]: ...\n",
        "class A(B[T = int]): ...\n",
        "f(type)[k=1]\n",
    ] {
        assert_eq!(PythonFrontend.parse(&unit(text)).diagnostics.len(), 1, "{text}");
    }
}

#[test]
fn an_error_after_a_type_parameter_default_is_reported_where_it_is() {
    for (text, line) in [
        ("class A[T = int]: ...\n\ndef f(x:\n    pass\n", 3),
        ("def f[T = int](): ...\n\n\nx = = 1\n", 4),
        ("x = 1\nclass A[T = ]: ...\n", 2),
    ] {
        let parsed = PythonFrontend.parse(&unit(text));
        assert_eq!(parsed.diagnostics.len(), 1, "{text}");
        assert_eq!(parsed.diagnostics[0].line(), Some(line), "{text}");
    }
}

/// The kinds of the children of each type parameter, and the text of its tokens.
fn type_parameters(text: &str) -> Vec<(Vec<String>, Vec<String>)> {
    find(text, "typeparam")
        .iter()
        .map(|parameter| {
            let kinds = parameter.children.iter().map(|c| c.kind.to_string()).collect();
            let mut texts = Vec::new();
            collect(parameter, &mut texts);
            (kinds, texts)
        })
        .collect()
}

#[test]
fn a_default_follows_its_type_parameter_in_the_tree() {
    for (text, kinds, texts) in [
        (
            "class A[T = int]: ...\n",
            &["name", "'='", "test"][..],
            &["T", "=", "int"][..],
        ),
        (
            "class A[T: str = int]: ...\n",
            &["name", "':'", "test", "'='", "test"],
            &["T", ":", "str", "=", "int"],
        ),
        (
            "def f[**P = []](): ...\n",
            &["'**'", "name", "'='", "test"],
            &["**", "P", "=", "[", "]"],
        ),
        (
            "type X[*Ts = *y] = Ts\n",
            &["'*'", "name", "'='", "'*'", "test"],
            &["*", "Ts", "=", "*", "y"],
        ),
        (
            "class A[*Ts = *  # a * b\n    y]: ...\n",
            &["'*'", "name", "'='", "'*'", "test"],
            &["*", "Ts", "=", "*", "y"],
        ),
    ] {
        assert_eq!(type_parameters(text), [(owned(kinds), owned(texts))], "{text}");
    }
}
