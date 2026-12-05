//! Direct cases of the cognitive complexity score: nesting, chains, flat tokens and the limit.

use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::cognitive_complexity::{
    CognitiveComplexityCheck, CognitiveTokens,
};
use ward_lang_jvm::domain::checks::descendant_count::CountedKinds;

fn set(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn scores(body: &str, max: usize) -> Vec<String> {
    let check = CognitiveComplexityCheck {
        kinds: set(&["methodDeclaration"]),
        tokens: CognitiveTokens {
            structures: CountedKinds {
                kinds: set(&["'if'", "'for'", "'while'", "'do'", "'catch'", "'?'"]),
                requires_sibling: BTreeMap::from([("'?'".to_owned(), "':'".to_owned())]),
                cancelled_by: BTreeMap::from([("'while'".to_owned(), "'do'".to_owned())]),
            },
            flat: set(&["'&&'", "'||'"]),
            chaining: set(&["'else'"]),
        },
        max,
        message: "{value}/{max}".to_owned(),
    };
    let text = format!("class A {{\n{body}\n}}\n");
    let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, &text).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    check
        .matches(&tree, &unit)
        .into_iter()
        .map(|hit| hit.message)
        .collect()
}

#[test]
fn nesting_adds_to_each_structure() {
    // if (+1), nested for (+2), nested while (+3) = 6
    let body = "void f(boolean a) { if (a) { for (;;) { while (a) { } } } }";
    assert_eq!(scores(body, 5), vec!["6/5"]);
    assert!(scores(body, 6).is_empty());
}

#[test]
fn an_else_if_chain_does_not_nest_and_a_plain_else_adds_one() {
    // if +1, else if +1, else +1
    let chain = "void f(boolean a, boolean b) { if (a) { } else if (b) { } else { } }";
    assert_eq!(scores(chain, 2), vec!["3/2"]);
    assert!(scores(chain, 3).is_empty());
}

#[test]
fn flat_tokens_add_one_each_and_a_do_while_counts_once() {
    // if +1, && +1, || +1
    let flat = "void f(boolean a, boolean b, boolean c) { if (a && b || c) { } }";
    assert_eq!(scores(flat, 2), vec!["3/2"]);
    let looped = "void f(boolean a) { do { } while (a); }";
    assert_eq!(scores(looped, 0), vec!["1/0"]);
}

#[test]
fn a_ternary_counts_only_with_its_colon() {
    let body = "int f(boolean a) { return a ? 1 : 2; }";
    assert_eq!(scores(body, 0), vec!["1/0"]);
}
