//! The cognitive complexity score and the kinds it counts, over trees written by hand.
use super::common::{branch, leaf, unit};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::AnalysisLanguage::Java;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{CognitiveComplexityCheck, CountedKinds, RuleCheck};

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn tok(kind: &str) -> SyntaxNode {
    leaf(kind, "t", 1, 1)
}

fn counted() -> CountedKinds {
    CountedKinds {
        kinds: set(&["'if'", "'for'"]),
        requires_sibling: BTreeMap::new(),
        cancelled_by: BTreeMap::new(),
        except_first_child: BTreeMap::new(),
    }
}

/// The scores, as `{value}/{max}`, that the check reports over a method holding `body`.
fn scores(body: Vec<SyntaxNode>, max: usize) -> Vec<String> {
    let check = CognitiveComplexityCheck {
        kinds: set(&["method"]),
        structures: counted(),
        flat: set(&["'&&'"]),
        chaining: set(&["'else'"]),
        max,
        message: "{value}/{max}".to_owned(),
    };
    let tree = branch("file", vec![branch("method", body)]);
    check
        .matches(&tree, &unit("A.java", Java, "x"))
        .into_iter()
        .map(|hit| hit.message)
        .collect()
}

/// `if (…) <body>` as a statement node.
fn if_statement(body: Vec<SyntaxNode>) -> SyntaxNode {
    let mut parts = vec![tok("'if'")];
    parts.extend(body);
    branch("ifStatement", parts)
}

#[test]
fn a_structure_inside_a_block_of_a_structure_adds_its_nesting() {
    // if +1, the if in its block +2
    let inner = if_statement(vec![tok("cond")]);
    let outer = if_statement(vec![tok("cond"), branch("block", vec![tok("'{'"), inner, tok("'}'")])]);
    assert_eq!(scores(vec![outer], 2), ["3/2"]);
}

#[test]
fn a_structure_that_is_the_body_of_a_structure_without_a_block_adds_its_nesting() {
    // if +1, the for that follows the condition +2
    let looped = branch("forStatement", vec![tok("'for'"), tok("cond")]);
    let outer = if_statement(vec![tok("cond"), looped]);
    assert_eq!(scores(vec![outer], 2), ["3/2"]);
}

#[test]
fn an_else_if_adds_one_without_nesting_and_a_plain_else_adds_one_too() {
    // if +1, else if +1, else +1
    let last = if_statement(vec![tok("cond"), tok("'else'"), branch("block", vec![tok("'{'")])]);
    let outer = if_statement(vec![tok("cond"), tok("'else'"), last]);
    assert_eq!(scores(vec![outer], 2), ["3/2"]);
}

#[test]
fn flat_tokens_add_one_each_and_a_childless_node_adds_nothing() {
    let outer = if_statement(vec![branch("cond", vec![tok("'&&'"), tok("'&&'")]), tok("empty")]);
    assert_eq!(scores(vec![outer, tok("empty")], 2), ["3/2"]);
}

/// A child of kind `kind` under a parent that holds `siblings` and then the child, which holds `first`.
fn counts(rules: &CountedKinds, kind: &str, siblings: &[&str], first: Option<&str>) -> bool {
    let child = match first {
        Some(first) => branch(kind, vec![leaf(first, "t", 1, 1)]),
        None => leaf(kind, "t", 1, 1),
    };
    let mut parts: Vec<SyntaxNode> = siblings.iter().map(|sibling| leaf(sibling, "t", 1, 1)).collect();
    parts.push(child.clone());
    let parent = branch("parent", parts);
    rules.counts(&parent, &child)
}

#[test]
fn a_kind_counts_only_when_every_sibling_rule_of_it_passes() {
    let rules = CountedKinds {
        kinds: set(&["a"]),
        requires_sibling: BTreeMap::from([("a".to_owned(), "needed".to_owned())]),
        cancelled_by: BTreeMap::from([("a".to_owned(), "cancel".to_owned())]),
        except_first_child: BTreeMap::from([("a".to_owned(), "skipped".to_owned())]),
    };
    assert!(counts(&rules, "a", &["needed"], None));
    assert!(counts(&rules, "a", &["needed"], Some("other")));
    assert!(!counts(&rules, "b", &["needed"], None), "a kind that is not counted");
    assert!(!counts(&rules, "a", &[], None), "the required sibling is missing");
    assert!(!counts(&rules, "a", &["other"], None), "another sibling is no help");
    assert!(!counts(&rules, "a", &["needed", "cancel"], None), "a sibling cancels it");
    assert!(!counts(&rules, "a", &["needed"], Some("skipped")), "its first child excludes it");
}

#[test]
fn a_kind_without_sibling_rules_counts_whatever_surrounds_it() {
    let rules = CountedKinds { kinds: set(&["a"]), ..CountedKinds::default() };
    assert!(counts(&rules, "a", &["x", "y"], Some("z")));
    assert!(!counts(&rules, "b", &["a"], None));
}
