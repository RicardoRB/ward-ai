//! The scope dump of every Swift scope fixture, syntax fixture and rule fixture equals the golden
//! the Java `SwiftScopeGoldenTest` wrote for it (`-Dward.scopes.update=true` over copies of the
//! sources). `golden/scopes/syntax/<name>.scopes` belongs to `ward-frontend/src/test/resources/swift`
//! and `golden/scopes/rules/<rule>/<case>.scopes` to `ward-cli/src/test/resources/rules/swift`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ScopeAnalysis};
use ward_analysis_api::domain::scope::dump;
use ward_frontend::infrastructure::swift::SwiftFrontend;
use ward_lang_swift::domain::scopes::SwiftScopes;

fn scopes_of(source: &str) -> String {
    let unit = SourceUnit::new("m.swift", AnalysisLanguage::Swift, source).unwrap();
    let tree = SwiftFrontend.parse(&unit).tree;
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    dump(&SwiftScopes::new(none).analyze(&unit, &tree))
}

#[test]
fn every_fixture_gives_the_java_dump() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/scopes");
    let mut names: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".swift"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 2);
    for name in names {
        let source = fs::read_to_string(folder.join(&name)).unwrap();
        let golden = fs::read_to_string(folder.join(name.replace(".swift", ".scopes"))).unwrap();
        assert_eq!(scopes_of(&source), golden, "{name}");
    }
}

fn goldens(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            goldens(&path, out);
        } else if path.extension().is_some_and(|e| e == "scopes") {
            out.push(path);
        }
    }
}

#[test]
fn every_syntax_and_rule_fixture_gives_the_java_dump() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let golden = manifest.join("tests/golden/scopes");
    let sources = [
        (golden.join("syntax"), manifest.join("../ward-frontend/src/test/resources/swift")),
        (golden.join("rules"), manifest.join("../../ward-cli/src/test/resources/rules/swift")),
    ];
    let mut checked = 0;
    let mut different = Vec::new();
    for (dumps, root) in sources {
        let mut found = Vec::new();
        goldens(&dumps, &mut found);
        for dump_path in found {
            let relative = dump_path.strip_prefix(&dumps).unwrap().with_extension("swift");
            let source = fs::read_to_string(root.join(&relative)).unwrap();
            checked += 1;
            if scopes_of(&source) != fs::read_to_string(&dump_path).unwrap() {
                different.push(relative.display().to_string());
            }
        }
    }
    assert!(different.is_empty(), "{} of {checked} differ: {different:?}", different.len());
    assert_eq!(checked, 469);
}
