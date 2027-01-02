//! The summary of a TypeScript file for the cross-file passes, read from a real parse.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{FileSummarizer, LanguageFrontend};
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::dependency::NodeFileSummarizer;
use ward_lang_node::domain::summary::KeyedNodeSummarizer;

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

/// #1399: the digest of what other files read of a file leaves out comments and layout, and holds
/// its declarations and the globals that its comments declare.
#[test]
fn the_types_digest_changes_with_the_declarations_and_the_declared_globals_only() {
    let digest = |source: &str| {
        let unit = SourceUnit::new("m.ts", AnalysisLanguage::TypeScript, source).expect("unit");
        KeyedNodeSummarizer.summarize(&unit, &TypeScriptFrontend.parse(&unit).tree).types_digest
    };
    let base = digest("export function load(): number { return 1; }\n");
    assert!(!base.is_empty());
    assert_eq!(digest("// note\nexport function load(): number {\n      return 1;\n}\n"), base);
    assert_ne!(digest("export function load(): string { return ''; }\n"), base);
    // a type the parser does not read is kept only as whether it is certainly not `any`
    let mapped = digest("export type Shape<T> = { [k in keyof T]: k };\n");
    assert_ne!(digest("export type Shape<T> = T extends string ? any : T;\n"), mapped);
    assert_ne!(digest("/* global host */\nexport function load(): number { return 1; }\n"), base);
}
