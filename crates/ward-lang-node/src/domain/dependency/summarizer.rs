//! Summarizes a TypeScript or JavaScript file from its syntax tree alone: its module references
//! (static, type-only, `require`, dynamic literal `import()`) and its exported names.

use crate::domain::project::modules::{self, ModuleSpecifier};
use ward_analysis_api::domain::ir::{FileSummary, Reference, SourceUnit, Symbol, SyntaxNode};
use ward_analysis_api::domain::port::FileSummarizer;

/// The summarizer of TypeScript and JavaScript files.
pub struct NodeFileSummarizer;

impl FileSummarizer for NodeFileSummarizer {
    fn summarize(&self, unit: &SourceUnit, tree: &SyntaxNode) -> FileSummary {
        let facts = modules::scan(tree);
        let exports: Vec<Symbol> = facts.exports.iter().map(symbol).collect();
        let mut declared = exports.clone();
        for name in facts.declared.iter().map(symbol) {
            if !declared.contains(&name) {
                declared.push(name);
            }
        }
        let imports = facts.specifiers.iter().map(reference).collect();
        FileSummary::declarations(unit.path(), exports, imports, declared)
    }
}

fn symbol(found: &modules::Symbol) -> Symbol {
    Symbol { name: found.name.clone(), span: found.span, kind: String::new(), detail: String::new() }
}

/// The reference as the resolver reads it back: `<kind>:<specifier>`.
fn reference(found: &ModuleSpecifier) -> Reference {
    Reference { specifier: format!("{}:{}", found.kind, found.specifier), span: found.span, type_checking: false }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;
    use ward_analysis_api::domain::port::LanguageFrontend;
    use ward_frontend::infrastructure::typescript::TypeScriptFrontend;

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
}
