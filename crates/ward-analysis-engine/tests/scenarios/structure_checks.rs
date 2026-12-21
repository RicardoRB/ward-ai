//! `required-node`, `duplicate`, the key search and the captures of a shape, over trees by hand.
use super::common::{branch, leaf};
use super::core_checks::reported;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Shape, first_descendant};

/// A token of kind `kind`.
fn tok(kind: &str) -> SyntaxNode {
    leaf(kind, "t", 9, 1)
}

/// A node `T` that starts on `line` and holds `children`.
fn t(line: usize, children: Vec<SyntaxNode>) -> SyntaxNode {
    let mut parts = vec![leaf("M", "m", line, 1)];
    parts.extend(children);
    branch("T", parts)
}

fn wrap(kind: &str, children: Vec<SyntaxNode>) -> SyntaxNode {
    if children.is_empty() { tok(kind) } else { branch(kind, children) }
}

/// The lines of the nodes `T` that `required-node` reports, with `extra` lines in its body.
fn lacking(extra: &str, nodes: Vec<SyntaxNode>) -> Vec<String> {
    let body = format!("check = \"required-node\"\nkinds = [\"T\"]\nmessage = \"m\"\n{extra}");
    reported(&body, "a.py", "x", branch("file", nodes))
}

#[test]
fn a_required_child_must_be_a_direct_child() {
    let nodes = vec![t(1, vec![tok("A")]), t(2, vec![tok("B")]), t(3, vec![wrap("X", vec![tok("A")])])];
    assert_eq!(lacking("child = [\"A\"]\n", nodes), ["2:1:m", "3:1:m"]);
}

#[test]
fn a_required_descendant_may_be_deep_but_not_inside_a_skipped_kind() {
    let nodes = vec![
        t(1, vec![tok("A")]),
        t(2, vec![wrap("X", vec![tok("A")])]),
        t(3, vec![wrap("S", vec![tok("A")])]),
        t(4, vec![tok("B")]),
    ];
    assert_eq!(lacking("descendant = [\"A\"]\nskip = [\"S\"]\n", nodes), ["3:1:m", "4:1:m"]);
}

#[test]
fn a_required_sibling_is_another_child_of_the_same_parent() {
    let nodes = vec![
        branch("G", vec![t(1, vec![]), tok("A")]),
        branch("G", vec![t(2, vec![]), tok("B")]),
        branch("G", vec![t(3, vec![])]),
    ];
    assert_eq!(lacking("sibling = [\"A\"]\n", nodes), ["2:1:m", "3:1:m"]);
}

#[test]
fn a_node_is_not_its_own_sibling() {
    let nodes = vec![branch("G", vec![t(1, vec![]), t(2, vec![])])];
    assert!(lacking("sibling = [\"T\"]\n", nodes).is_empty());
    assert_eq!(lacking("sibling = [\"A\"]\n", vec![branch("G", vec![t(1, vec![])])]), ["1:1:m"]);
}

fn empty_body() -> SyntaxNode {
    branch("body", vec![tok("'{'"), tok("'}'")])
}

#[test]
fn an_empty_body_or_an_exempt_child_exempts_a_node_from_the_requirement() {
    let nodes = vec![
        t(1, vec![empty_body()]),
        t(2, vec![wrap("W", vec![empty_body()])]),
        t(3, vec![wrap("S", vec![empty_body()])]),
        t(4, vec![tok("X")]),
        t(5, vec![branch("body", vec![tok("'{'"), tok("stmt"), tok("'}'")])]),
        t(6, vec![tok("E")]),
    ];
    let extra = "child = [\"A\"]\nempty-body = [\"body\"]\nskip = [\"S\"]\nexempt-child = [\"E\"]\n";
    assert_eq!(lacking(extra, nodes), ["3:1:m", "4:1:m", "5:1:m"]);
}

#[test]
fn an_empty_body_path_follows_each_step_down_to_a_body_of_punctuation_only() {
    let nodes = vec![
        t(1, vec![branch("decl", vec![empty_body()])]),
        t(2, vec![branch("decl", vec![branch("body", vec![tok("stmt")])])]),
        t(3, vec![branch("other", vec![empty_body()])]),
    ];
    assert_eq!(lacking("child = [\"A\"]\nempty-body = [\"decl>body\"]\n", nodes), ["2:1:m", "3:1:m"]);
}

fn item(line: usize, text: &str) -> SyntaxNode {
    branch("I", vec![leaf("N", text, line, 1)])
}

fn duplicates(extra: &str, items: Vec<SyntaxNode>) -> Vec<String> {
    let body = format!("check = \"duplicate\"\nkinds = [\"P\"]\nitems = [\"I\"]\nmessage = \"dup {{value}}\"\n{extra}");
    reported(&body, "a.py", "x", branch("file", vec![branch("P", items)]))
}

#[test]
fn an_item_whose_text_repeats_an_earlier_item_is_reported_at_the_repeat() {
    let items = vec![item(1, "a"), item(2, "b"), item(3, "a")];
    assert_eq!(duplicates("", items), ["3:1:dup a"]);
}

#[test]
fn an_item_is_compared_by_the_key_node_it_holds() {
    let keyed = |line: usize, key: &str| branch("I", vec![leaf("K", key, line, 1), leaf("V", "same", line, 5)]);
    let items = vec![keyed(1, "a"), keyed(2, "b"), keyed(3, "a")];
    assert_eq!(duplicates("key = \"K\"\n", items), ["3:1:dup a"]);
}

#[test]
fn a_getter_and_a_setter_of_one_name_are_not_duplicates() {
    let accessor = |line: usize, role: &str| branch("I", vec![leaf("N", "p", line, 1), leaf(role, role, line, 3)]);
    let items = vec![accessor(1, "get"), accessor(2, "set"), accessor(3, "get")];
    let extra = "key = \"N\"\naccessors = [\"get\", \"set\"]\n";
    assert_eq!(duplicates(extra, items), ["3:1:dup p"]);
}

fn nested(kind: &str, leaf_kind: &str) -> SyntaxNode {
    branch("top", vec![branch(kind, vec![tok(leaf_kind)])])
}

#[test]
fn the_first_descendant_search_does_not_enter_a_skipped_kind() {
    let skip: BTreeSet<String> = ["S".to_owned()].into();
    assert!(first_descendant(&nested("W", "target"), "target", &skip).is_some());
    assert!(first_descendant(&nested("S", "target"), "target", &skip).is_none());
    assert!(first_descendant(&nested("W", "other"), "target|other", &skip).is_some());
}

#[test]
fn a_shape_with_a_capture_anywhere_has_captures_and_one_without_has_none() {
    let has = |text: &str| Shape::parse(text).expect("shape").has_captures();
    assert!(has("(call $n ..)"));
    assert!(has("(call (inner $n))"));
    assert!(has("(call (^ (inner $n)))"));
    assert!(!has("(call _ (inner b) ..)"));
    assert!(!has("(call #name ..)"));
}
