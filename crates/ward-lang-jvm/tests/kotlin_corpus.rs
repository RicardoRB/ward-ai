//! The Kotlin rules of the `strict` preset and every Kotlin security rule over the five pinned corpora
//! (Okio, Spring PetClinic Kotlin, Ktor samples, kotlinx.serialization and Moshi), compared with the
//! committed per-rule counts of `testdata/benchmark/kotlin-corpus-report.txt`, as
//! `KotlinCorpusSmokeTest` runs them: one run over every file, no type facts (the rules that need
//! them are listed as not run), each finding counted once per line. The report holds the totals of
//! all five projects, so the test runs all five; it compares every line but the `#` header.
//! It also fails when a file is left without analysis, when a label names no finding, when a finding of the
//! seeded sample of 20 per rule has no label, when a label has no reason, when a finding labelled fp is
//! not listed in `kotlin-corpus-approximations.txt` and when a rule is below its precision minimum
//! (`tests/support/precision.rs` of `ward-analysis-engine`).
//!
//! Skipped unless `WARD_CORPUS_KOTLIN` is set. The sources sit in the folder `target/corpus/out/kotlin`
//! of the repository (`sh testdata/corpus/fetch-corpora.sh testdata/corpus/archives.txt <cache> target/corpus/out kotlin`):
//!
//! ```text
//! WARD_CORPUS_KOTLIN=1 cargo test --release -p ward-lang-jvm --test kotlin_corpus -- --nocapture
//! ```

mod corpus_shared;

use corpus_shared::{Corpus, Outcome, engine_over, failed_files, only, print_findings, print_rule_errors, repository};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage};
use ward_analysis_engine::application::rule::{FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::application::JVM_RULE_FILES;
use ward_lang_jvm::application::checks::kotlin_providers;
use ward_lang_jvm::domain::flow::KotlinControlFlow;
use ward_lang_jvm::domain::kotlin_scopes::KotlinScopes;
use ward_lang_jvm::infrastructure::builtins::KotlinBuiltins;

const CORPUS: Corpus = Corpus {
    variable: "WARD_CORPUS_KOTLIN",
    language: AnalysisLanguage::Kotlin,
    name: "kotlin",
    extension: "kt",
    projects: &[
        ("okio", "okio-parent-3.18.2"),
        ("spring-petclinic-kotlin", "spring-petclinic-kotlin-3.2.0"),
        ("ktor-samples", "ktor-samples-e9763d69954723094da05c3d57b34755b9a1359a"),
        ("kotlinx-serialization", "kotlinx.serialization-1.13.0"),
        ("moshi", "moshi-parent-1.15.0"),
    ],
};

fn rule_files() -> Vec<PathBuf> {
    JVM_RULE_FILES
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| name.contains("/kotlin/"))
        .map(|name| repository().join("crates/ward-lang-jvm/resources").join(name))
        .collect()
}

/// The Kotlin rules of the strict preset and the Kotlin security rules, in id order.
fn selected() -> Vec<RuleDefinition> {
    CORPUS.selected(&rule_files(), |_| true)
}

fn support() -> FrontendSupport {
    FrontendSupport::new(AnalysisLanguage::Kotlin, Arc::new(KotlinFrontend))
        .with_scopes(Arc::new(KotlinScopes::new(Arc::new(KotlinBuiltins))))
        .with_flow(Arc::new(KotlinControlFlow))
        .with_capabilities([RuleCapability::Dataflow, RuleCapability::Taint])
}

/// An engine over the Kotlin frontend, its scopes and control flow, without type facts.
fn engine() -> (RuleEngine, Vec<FrontendSupport>) {
    (engine_over(kotlin_providers(), "kotlin.toml"), vec![support()])
}

/// The row of a report line: its first field, or two for a security row.
fn row_key(line: &str) -> String {
    let width = if line.starts_with("security | ") { 2 } else { 1 };
    line.split(" | ").take(width).collect::<Vec<_>>().join(" | ")
}

#[test]
fn the_corpora_give_the_committed_report() {
    if std::env::var_os(CORPUS.variable).is_none() {
        return;
    }
    let rules = selected();
    if CORPUS.announce_ids(&rules) {
        return;
    }
    let start = Instant::now();
    let rules = only(rules);
    let units = CORPUS.sources(None);
    let (runner, frontends) = engine();
    let result = runner.run(&units, &frontends, &rules);
    let project = runner.run_project(&units, &frontends, &rules);
    eprintln!("run: {} files, {:.1}s", units.len(), start.elapsed().as_secs_f64());
    print_rule_errors(&result);
    let findings: Vec<AnalysisFinding> = result.findings().iter().chain(&project).cloned().collect();
    if std::env::var_os("WARD_CORPUS_RULE").is_some() {
        print_findings(&findings);
        return;
    }
    let gated = CORPUS.gate(findings, &rules);
    if std::env::var_os("WARD_CORPUS_DUMP").is_some() {
        let (found, low) = corpus_shared::precision::found_places(gated.iter());
        CORPUS.dump_places(&found, &low);
    }
    let failed = failed_files(&result);
    let not_run: BTreeSet<String> = result.not_run().iter().map(|rule| rule.rule_id.clone()).collect();
    let outcome = Outcome { units: &units, rules: &rules, failed: &failed, not_run: &not_run, gated: &gated };
    CORPUS.assert_report(&outcome, row_key, |_| true);
}
