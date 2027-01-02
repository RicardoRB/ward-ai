//! What the project checks read of current module syntax; the test parses trees, which the domain
//! unit tests cannot.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::domain::project::imports::imported_names;
use ward_lang_node::domain::project::modules::scan;

fn trees(source: &str) -> [SyntaxNode; 2] {
    let unit = |path, language| SourceUnit::new(path, language, source).expect("unit");
    let typescript = TypeScriptFrontend.parse(&unit("m.ts", AnalysisLanguage::TypeScript));
    let javascript = JavaScriptFrontend.parse(&unit("m.js", AnalysisLanguage::JavaScript));
    assert!(typescript.diagnostics.is_empty() && javascript.diagnostics.is_empty(), "{source}");
    [typescript.tree, javascript.tree]
}

fn modules(tree: &SyntaxNode) -> Vec<(&'static str, String)> {
    scan(tree).specifiers.into_iter().map(|reference| (reference.kind, reference.specifier)).collect()
}

fn bindings(tree: &SyntaxNode) -> Vec<(String, String)> {
    imported_names(tree).into_iter().map(|name| (name.member, name.local)).collect()
}

fn pair(left: &str, right: &str) -> (String, String) {
    (left.to_owned(), right.to_owned())
}

#[test]
fn a_phased_import_counts_as_an_import_of_the_module() {
    let source = "import defer * as ns from './a';\nimport source wasm from './b';\nimport defer from './c';\n";
    for tree in trees(source) {
        assert_eq!(modules(&tree), [("static", "./a".to_owned()), ("static", "./b".to_owned()), ("static", "./c".to_owned())]);
        assert_eq!(bindings(&tree), [pair("*", "ns"), pair("default", "wasm"), pair("default", "defer")]);
    }
}

#[test]
fn a_phased_dynamic_import_counts_as_a_dynamic_import() {
    for tree in trees("const a = import.defer('./a');\nconst b = import.source('./b');\nconst u = import.meta.url;\n") {
        assert_eq!(modules(&tree), [("dynamic", "./a".to_owned()), ("dynamic", "./b".to_owned())]);
    }
}

#[test]
fn a_re_export_with_attributes_names_its_module_and_its_exports() {
    let source = "export { a as b } from './a.json' with { type: 'json' };\nexport * as ns from './b.json' assert { type: 'json' };\n";
    for tree in trees(source) {
        assert_eq!(modules(&tree), [("static", "./a.json".to_owned()), ("static", "./b.json".to_owned())]);
        let exports: Vec<String> = scan(&tree).exports.into_iter().map(|symbol| symbol.name).collect();
        assert_eq!(exports, ["b", "ns"]);
    }
}

#[test]
fn a_name_called_type_is_exported_and_imported() {
    for tree in trees("import { type } from './a';\nexport { type, type as kind } from './b';\n") {
        assert_eq!(modules(&tree), [("static", "./a".to_owned()), ("static", "./b".to_owned())]);
        let exports: Vec<String> = scan(&tree).exports.into_iter().map(|symbol| symbol.name).collect();
        assert_eq!(exports, ["type", "kind"]);
        assert_eq!(bindings(&tree), [pair("type", "type")]);
    }
}

#[test]
fn an_exported_name_that_is_a_keyword_of_types_is_an_export() {
    let source = "export { string, of, a as async, b as default } from './a';\n";
    for tree in trees(source) {
        let exports: Vec<String> = scan(&tree).exports.into_iter().map(|symbol| symbol.name).collect();
        assert_eq!(exports, ["string", "of", "async"]);
    }
}
