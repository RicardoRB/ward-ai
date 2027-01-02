//! Whether an array callback with a `try` can run to its end, read from the loops it holds.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::checks::flow::{ArrayCallbackOptions, NodeArrayCallbackReturnCheck};

/// The number of findings on a `map` callback whose `try` body is `body` and whose `catch` returns.
fn found_with_try_body(body: &str) -> usize {
    let text = format!("[1].map((x) => {{ try {{ {body} }} catch {{ return 1; }} }});");
    let unit = SourceUnit::new("a.ts", AnalysisLanguage::TypeScript, text).expect("a valid unit");
    let tree = TypeScriptFrontend.parse(&unit).tree;
    let options = ArrayCallbackOptions { allow_implicit: false, check_for_each: false, allow_void: false };
    NodeArrayCallbackReturnCheck::new(options, "m".to_owned()).matches(&tree, &unit).len()
}

#[test]
fn a_for_loop_with_a_test_that_can_fail_lets_the_callback_run_to_its_end() {
    assert_eq!(found_with_try_body("for (; x > 0; ) { x--; }"), 1);
    assert_eq!(found_with_try_body("for (; ; ) { x--; }"), 0);
}
