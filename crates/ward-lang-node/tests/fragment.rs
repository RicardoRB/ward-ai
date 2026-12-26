//! The fragment adapter reads a text with the frontend of its language and gives no tree for a
//! text with a syntax error.

use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_lang_node::infrastructure::fragment::parse_fragment;

fn parses(text: &str, language: AnalysisLanguage, jsx: bool) -> bool {
    parse_fragment(text, language, jsx).is_some()
}

#[test]
fn a_text_with_a_syntax_error_has_no_tree() {
    assert!(!parses("let x = ;", AnalysisLanguage::JavaScript, false));
    assert!(!parses("let x = ;", AnalysisLanguage::TypeScript, false));
}

#[test]
fn a_valid_text_has_a_tree_with_the_statements_it_holds() {
    let tree = parse_fragment("let x = 1;\nf(x);", AnalysisLanguage::TypeScript, false).expect("a tree");
    assert!(!tree.children.is_empty());
    assert!(parses("let x = 1;", AnalysisLanguage::JavaScript, false));
}

#[test]
fn javascript_is_read_by_the_javascript_frontend_where_the_two_languages_differ() {
    assert!(parses("const view = <div />;", AnalysisLanguage::JavaScript, false));
    assert!(!parses("const view = <div />;", AnalysisLanguage::TypeScript, false));
}

#[test]
fn the_jsx_flag_selects_tsx_for_typescript() {
    assert!(parses("const view = <div />;", AnalysisLanguage::TypeScript, true));
    assert!(parses("const cast = <number>value;", AnalysisLanguage::TypeScript, false));
    assert!(!parses("const cast = <number>value;", AnalysisLanguage::TypeScript, true));
}
