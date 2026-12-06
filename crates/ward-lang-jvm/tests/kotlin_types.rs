//! The native Kotlin type facts of every syntax node of each file under `types/kotlin`, compared
//! with the facts 0.12.4's `NativeJvmTypeFacts` gives the same file over the same JDK (the
//! `.facts` beside it). The files hold the scenarios of 0.12.x's Kotlin typer tests and, under
//! `rules/`, the fixtures of every Kotlin rule that ships a `types.json`; each folder under
//! `projects/` is a project whose `App.kt` uses the classes of the Java files beside it, found by
//! package as 0.12.x found them in the source roots. A member list longer than 20 is its count.
#[path = "common/facts_dump.rs"]
mod facts_dump;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::KotlinTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

const UNIT: &str = "src/App.kt";

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ward-lang-jvm/src/test/resources/types/kotlin")
}

/// The facts of the Kotlin file `file`, which sees the classes of the Java files `java`.
fn dump(file: &Path, java: &BTreeMap<String, SyntaxNode>) -> String {
    let text = fs::read_to_string(file).expect("source");
    let unit = SourceUnit::new(UNIT, AnalysisLanguage::Kotlin, &text).expect("unit");
    let tree = KotlinFrontend.parse(&unit).tree;
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = KotlinTypeFacts::new(library, Arc::new(JavaFrontend)).of(BTreeMap::from([(UNIT.to_owned(), tree.clone())]), java);
    facts_dump::dump(&facts, &unit, &tree)
}

#[test]
fn every_file_gives_the_facts_of_0_12_4() {
    let mut cases: Vec<(PathBuf, PathBuf, BTreeMap<String, SyntaxNode>)> = [folder(), folder().join("rules")]
        .iter()
        .flat_map(|dir| fs::read_dir(dir).expect("folder").filter_map(|entry| Some(entry.ok()?.path())))
        .filter(|path| path.extension().is_some_and(|ext| ext == "kt"))
        .map(|file| (file.clone(), file.with_extension("facts"), BTreeMap::new()))
        .collect();
    for project in fs::read_dir(folder().join("projects")).expect("projects").filter_map(Result::ok) {
        let mut java = BTreeMap::new();
        facts_dump::sources(&project.path(), AnalysisLanguage::Java, &JavaFrontend, &mut java);
        cases.push((project.path().join("App.kt"), project.path().join("App.facts"), java));
    }
    cases.sort_by(|a, b| a.0.cmp(&b.0));
    let differing: Vec<String> = cases
        .iter()
        .filter_map(|(file, golden, java)| {
            let expected = fs::read_to_string(golden).expect("golden");
            let found = dump(file, java);
            let expected = if expected.trim().is_empty() { String::new() } else { expected };
            (found != expected).then(|| format!("{}\n--- expected\n{expected}--- found\n{found}", file.display()))
        })
        .collect();
    assert!(differing.is_empty(), "{} of {} files differ:\n{}", differing.len(), cases.len(), differing.join("\n"));
}
