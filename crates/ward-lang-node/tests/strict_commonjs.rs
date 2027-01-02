//! The strict check reads a `.cts` source with a TypeScript export declaration as a module (#1013).
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::domain::check::RuleCheck;
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::checks::eslint::strict::{StrictDirectiveCheck, StrictMode};

fn lines(path: &str, text: &str) -> Vec<usize> {
    let unit = SourceUnit::new(path, AnalysisLanguage::TypeScript, text).unwrap();
    let tree = TypeScriptFrontend.parse(&unit).tree;
    let check = StrictDirectiveCheck::new(StrictMode::Safe, BTreeMap::new());
    check.matches(&tree, &unit).iter().filter_map(|found| found.span).map(|span| span.start_line()).collect()
}

#[test]
fn a_commonjs_typescript_source_with_an_export_declaration_is_a_module() {
    assert!(lines("a.cts", "export const answer = 42;\n").is_empty());
    assert!(lines("a.cts", "#!/usr/bin/env node\nexport function f(): void {}\n").is_empty());
    assert_eq!(lines("a.cts", "const answer = 42;\n"), [1]);
}
