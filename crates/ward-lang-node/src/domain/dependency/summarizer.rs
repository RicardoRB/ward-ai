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
