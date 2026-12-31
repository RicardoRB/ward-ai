//! Every rule that a corpus measures is run by its corpus test. The engine has one run per scope
//! (each file, the project, the summaries of the project, the tokens of the project), and a rule
//! whose run a corpus test does not call reports nothing there, so its report says 0 findings and
//! its precision is never measured. The test reads the sources of the corpus tests, so it needs no
//! corpus.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::AnalysisLanguage as Language;
use ward_analysis_engine::application::rule::{is_duplicate_rule, is_symbols_rule};
use ward_analysis_engine::domain::rule::RulePreset;
use ward_cli::infrastructure::analysis::{bundled_catalog, bundled_toolkit};

const SHARED_JVM: &str = "ward-lang-jvm/tests/corpus_shared/mod.rs";
/// The sources of the corpus test of each language that has a corpus.
const CORPORA: [(Language, &[&str]); 8] = [
    (Language::Java, &["ward-lang-jvm/tests/java_corpus.rs", SHARED_JVM]),
    (Language::Kotlin, &["ward-lang-jvm/tests/kotlin_corpus.rs", SHARED_JVM]),
    (Language::Python, &["ward-lang-python/tests/python_fixtures/corpus.rs"]),
    (Language::Swift, &["ward-lang-swift/tests/swift_corpus.rs"]),
    (Language::Rust, &["ward-lang-rust/tests/rust_fixtures/corpus.rs", "ward-lang-rust/tests/rust_fixtures/corpus_project.rs"]),
    (Language::CSharp, &["ward-lang-csharp/tests/csharp_fixtures/corpus.rs"]),
    (Language::TypeScript, &["ward-cli/tests/typescript_javascript_corpus.rs"]),
    (Language::JavaScript, &["ward-cli/tests/typescript_javascript_corpus.rs"]),
];
const SECURITY: &str = "security";

#[test]
fn every_rule_that_a_corpus_measures_is_run_by_its_corpus_test() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("crates");
    let toolkit = bundled_toolkit();
    let (catalog, errors) = bundled_catalog();
    assert!(errors.is_empty(), "{errors:?}");
    let mut missing = BTreeMap::new();
    for (language, sources) in CORPORA {
        let text: String = sources.iter().map(|path| fs::read_to_string(crates.join(path)).expect("corpus test")).collect();
        let measured: Vec<_> = catalog
            .iter()
            .filter(|rule| rule.covers(language) && (rule.category() == SECURITY || RulePreset::Strict.selects(rule)))
            .cloned()
            .collect();
        let waiting = toolkit.engine.waiting_rules(&measured);
        for rule in &measured {
            let run = if is_symbols_rule(rule) {
                ".run_symbols("
            } else if is_duplicate_rule(rule) {
                ".run_duplicates("
            } else if waiting.contains(rule.id()) {
                ".run_project"
            } else {
                ".run("
            };
            if !text.contains(run) {
                missing.entry(format!("{language:?} {run}")).or_insert_with(BTreeSet::new).insert(rule.id().to_owned());
            }
        }
    }
    assert!(missing.is_empty(), "rules that no corpus test runs: {missing:#?}");
}
