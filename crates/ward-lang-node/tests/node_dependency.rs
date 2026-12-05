//! The summary of a TypeScript file for the cross-file passes, read from a real parse.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{FileSummarizer, LanguageFrontend};
use ward_frontend::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::dependency::NodeFileSummarizer;

#[test]
fn references_carry_their_kind_and_declarations_follow_the_exports() {
    let source = "import type { A } from './a';\nimport { type } from './t';\nimport './side';\nconst b = require('./b');\nconst c = import('./c');\nexport const x = 1;\nfunction inner() { const hidden = 2; }\n";
    let unit = SourceUnit::new("m.ts", AnalysisLanguage::TypeScript, source).expect("unit");
    let summary = NodeFileSummarizer.summarize(&unit, &TypeScriptFrontend.parse(&unit).tree);
    let imports: Vec<&str> = summary.imports.iter().map(|r| r.specifier.as_str()).collect();
    assert_eq!(imports, ["type:./a", "static:./t", "static:./side", "require:./b", "dynamic:./c"]);
    let declared: Vec<&str> = summary.declared.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(declared, ["x", "b", "c", "inner"]);
}
