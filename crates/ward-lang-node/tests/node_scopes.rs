//! The scope dump of every JavaScript and TypeScript fixture of the Java `NodeScopeGoldenTest`
//! equals its committed `.scopes` golden.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ScopeAnalysis};
use ward_analysis_api::domain::scope::dump;
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_node::domain::scopes::NodeScopes;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/lang-node/scopes")
}

/// The dump of `source`, analysed as the Java fixture does: unit path `m`, no builtins.
fn scopes_of(source: &str, typescript: bool) -> String {
    let language = if typescript {
        AnalysisLanguage::TypeScript
    } else {
        AnalysisLanguage::JavaScript
    };
    let unit = SourceUnit::new("m", language, source).unwrap();
    let tree = if typescript {
        TypeScriptFrontend.parse(&unit).tree
    } else {
        JavaScriptFrontend.parse(&unit).tree
    };
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    dump(&NodeScopes::new(none).analyze(&unit, &tree))
}

fn fixtures() -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in ["javascript", "typescript"] {
        for entry in fs::read_dir(root().join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "js" || e == "ts") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn every_fixture_gives_the_java_dump() {
    let fixtures = fixtures();
    assert_eq!(fixtures.len(), 6);
    let mut differing = Vec::new();
    for fixture in fixtures {
        let source = fs::read_to_string(&fixture).unwrap();
        let typescript = fixture.extension().is_some_and(|e| e == "ts");
        let golden = fs::read_to_string(fixture.with_extension("scopes")).unwrap();
        let actual = scopes_of(&source, typescript);
        if actual != golden {
            differing.push(format!(
                "{}\n--- expected\n{golden}--- actual\n{actual}",
                fixture.display()
            ));
        }
    }
    assert!(differing.is_empty(), "{}", differing.join("\n"));
}

#[test]
fn an_optional_chain_reads_its_base_and_its_computed_keys_but_not_its_member_names() {
    let dump = scopes_of("var a, b, k, f;\nvar r = a?.name?.[k].deep(b)?.(f);\n", false);
    for read in ["2:9 a read", "2:19 k read", "2:27 b read", "2:32 f read"] {
        assert!(dump.contains(read), "{dump}");
    }
    assert!(!dump.contains("name") && !dump.contains("deep"), "{dump}");
}

#[test]
fn a_type_annotation_reads_the_type_it_names_and_the_namespace_of_a_dotted_name() {
    let dump = scopes_of("type T = number;\nnamespace N { export type U = string; }\nlet a: T;\nlet b: N.U;\n", true);
    assert!(dump.contains("3:8 T read -> module type T @1:6"), "{dump}");
    assert!(dump.contains("4:8 N read -> module type N @2:11"), "{dump}");
}
