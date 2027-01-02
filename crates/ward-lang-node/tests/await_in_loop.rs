//! Which awaits of a loop `no-await-in-loop` reports, on the shapes the fixtures do not hold.
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::checks::eslint::loops::AwaitInLoopCheck;

/// The lines of the reported awaits.
fn lines(text: &str) -> Vec<usize> {
    let unit = SourceUnit::new("a.ts", AnalysisLanguage::TypeScript, text).expect("a valid unit");
    let tree = TypeScriptFrontend.parse(&unit).tree;
    let check = AwaitInLoopCheck::new("m".to_owned(), Certainty::High);
    check.matches(&tree, &unit).iter().filter_map(|found| found.span).map(|span| span.start_line()).collect()
}

#[test]
fn functions_that_only_call_each_other_are_no_delay() {
    let text = "function a() { return b(); }\nfunction b() { return a(); }\nconst c = c;\nfor (;;) {\n  await a();\n  await c;\n}";
    assert_eq!(lines(text), vec![5, 6]);
}

#[test]
fn a_name_that_two_functions_share_is_a_delay_only_when_both_wait() {
    let text = "import { sleep } from './t';\nfunction nap() { return sleep(1); }\nclass A { nap() {} m() { function nap() { return 1; } } }\nfor (;;) {\n  await nap();\n}";
    assert_eq!(lines(text), vec![5]);
}

#[test]
fn findings_of_nested_loops_stay_in_source_order() {
    let text = "for (;;) {\n  for (;;) {\n    await x();\n  }\n  await y();\n}";
    assert_eq!(lines(text), vec![3, 5]);
}

#[test]
fn a_local_function_that_is_a_promisified_callback_is_no_delay() {
    let text = "import { promisify } from 'util';\nconst sleep = promisify(db.flush);\nfor (;;) {\n  await sleep();\n}";
    assert_eq!(lines(text), vec![4]);
}

#[test]
fn yielding_to_the_event_loop_is_no_delay() {
    let text = "for (;;) {\n  await new Promise(resolve => setImmediate(resolve));\n}";
    assert_eq!(lines(text), vec![2]);
}

#[test]
fn a_function_expression_that_waits_is_a_delay() {
    let text = "const nap = function (ms) { return new Promise(resolve => setTimeout(resolve, ms)); };\nfor (;;) {\n  await x();\n  await nap(1);\n}";
    assert!(lines(text).is_empty());
}

#[test]
fn a_delay_name_bound_to_another_value_is_no_delay() {
    for binding in [
        "const sleep = job.hibernate;",
        "const sleep = queue.make(1);",
        "const sleep = { run: 1 };",
        "const { hibernate: sleep } = job;",
        "const sleep = require('some-package');",
        "const sleep = hibernate;",
        "const sleep = job.sleep ?? job.hibernate;",
    ] {
        let text = format!("{binding}\nfor (;;) {{\n  await sleep();\n}}");
        assert_eq!(lines(&text), vec![3], "{binding}");
    }
}

#[test]
fn a_parameter_or_an_import_counts_by_its_name() {
    let parameter = "function f(sleep) { for (;;) { sleep(); } }\nfunction g() { const sleep = job.hibernate; }\nasync function h(sleep) {\n  for (;;) {\n    await sleep();\n  }\n}";
    assert!(lines(parameter).is_empty());
    let import = "import { sleep } from 'x';\nfunction g() { const sleep = job.hibernate; }\nfor (;;) {\n  await sleep();\n}";
    assert!(lines(import).is_empty());
    let bare = "const f = sleep => 1;\nconst sleep = job.hibernate;\nfor (;;) {\n  await sleep();\n}";
    assert!(lines(bare).is_empty());
}
