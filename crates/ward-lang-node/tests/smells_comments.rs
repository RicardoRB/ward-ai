//! The decisions of the commented-out-code check (#1343) that sit at the edges of its helpers.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::checks::smells::commented_out_code::CommentedOutCodeCheck;
use ward_lang_node::infrastructure::fragment::parse_fragment;

fn commented(text: &str) -> usize {
    commented_in("a.ts", text)
}

fn commented_in(path: &str, text: &str) -> usize {
    let unit = SourceUnit::new(path, AnalysisLanguage::TypeScript, text).expect("a valid unit");
    let tree = TypeScriptFrontend.parse(&unit).tree;
    CommentedOutCodeCheck::new(parse_fragment, "m".to_owned()).matches(&tree, &unit).len()
}

#[test]
fn a_backtick_fence_inside_a_comment_hides_code_that_does_not_start_with_it() {
    assert_eq!(commented("// a = \"```\";"), 0);
    assert_eq!(commented("// a = \"''\";"), 1);
}

#[test]
fn an_argument_that_mixes_a_name_with_something_else_is_not_a_bare_name() {
    assert_eq!(commented("// run(a + 1)"), 1);
    assert_eq!(commented("// run(a, 'x')"), 1);
    assert_eq!(commented("// run(a + b)"), 0);
}

#[test]
fn a_tsx_file_reads_its_comments_as_jsx_and_a_ts_file_does_not() {
    assert_eq!(commented_in("a.ts", "// a = <number>b;"), 1);
    assert_eq!(commented_in("a.tsx", "// a = <number>b;"), 0);
}
