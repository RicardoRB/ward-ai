//! The Kotlin rules of the `strict` preset and every Kotlin security rule over the five pinned corpora
//! (Okio, Spring PetClinic Kotlin, Ktor samples, kotlinx.serialization and Moshi), compared with the
//! committed per-rule counts of `testdata/benchmark/kotlin-corpus-report.txt`, as
//! `KotlinCorpusSmokeTest` runs them, but one run per project: each project's rules get the native
//! type facts of its own Kotlin and Java files over the JDK classes, as the gate gives them (without a
//! JDK the rules that need them are listed as not run), each finding counted once per line. The report holds the totals of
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

use corpus_shared::{Corpus, Outcome, ProjectRuns, engine_over, only, print_findings, repository, run_by_project};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::{FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::application::JVM_RULE_FILES;
use ward_lang_jvm::application::checks::kotlin_providers;
use ward_lang_jvm::domain::flow::KotlinControlFlow;
use ward_lang_jvm::domain::kotlin_scopes::KotlinScopes;
use ward_lang_jvm::domain::types::KotlinTypeFacts;
use ward_lang_jvm::infrastructure::builtins::KotlinBuiltins;
use ward_lang_jvm::infrastructure::types::jdk_for_release;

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
        // the duplicate code rules of Java and Kotlin share one file
        .filter(|name| name.contains("/kotlin/") || name.ends_with("/duplication-jvm.toml"))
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

/// An engine over the Kotlin frontend, its scopes, its control flow and, as the gate gives them, the
/// native type facts over the JDK classes. Without a JDK the rules that need them are not run.
fn engine() -> (RuleEngine, FrontendSupport) {
    let support = match jdk_for_release(None) {
        Some(jdk) => support().with_type_facts(Arc::new(KotlinTypeFacts::new(jdk, Arc::new(JavaFrontend)))),
        None => support(),
    };
    (engine_over(kotlin_providers(), "kotlin.toml"), support)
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
    let java = CORPUS.sources_of(AnalysisLanguage::Java, "java", None);
    let (runner, support) = engine();
    let ProjectRuns { findings, failed, not_run } = run_by_project(&runner, &support, &units, &java, &rules);
    eprintln!("run: {} files, {:.1}s", units.len(), start.elapsed().as_secs_f64());
    if std::env::var_os("WARD_CORPUS_RULE").is_some() {
        print_findings(&findings);
        return;
    }
    let gated = CORPUS.gate(findings, &rules);
    if std::env::var_os("WARD_CORPUS_DUMP").is_some() {
        let (found, low) = corpus_shared::precision::found_places(gated.iter());
        CORPUS.dump_places(&found, &low);
    }
    let outcome = Outcome { units: &units, rules: &rules, failed: &failed, not_run: &not_run, gated: &gated };
    CORPUS.assert_report(&outcome, row_key, |_| true);
}

/// Runs on every `cargo test`: the run of the corpus gives each project the types of its own Kotlin
/// and Java files (#1373).
#[test]
fn the_corpus_run_gives_each_project_the_types_of_its_own_files() {
    const RULE: &str = "ward:kotlin/unreachable-catch-block";
    let (runner, support) = engine();
    let unit = |path: &str, language, text: &str| SourceUnit::new(path, language, text).expect("unit");
    // The second catch is unreachable only when another file of project `a` says what it catches.
    let user = |error: &str| format!("class {error}User {{ fun f() {{ try {{ g() }} catch (e: Exception) {{}} catch (e: {error}) {{}} }} }}\n");
    let kotlin = [
        unit("a/KotlinError.kt", AnalysisLanguage::Kotlin, "class KotlinError : Exception()\n"),
        unit("a/KotlinErrorUser.kt", AnalysisLanguage::Kotlin, &user("KotlinError")),
        unit("a/JavaErrorUser.kt", AnalysisLanguage::Kotlin, &user("JavaError")),
        unit("b/KotlinErrorUser.kt", AnalysisLanguage::Kotlin, &user("KotlinError")),
        unit("b/JavaErrorUser.kt", AnalysisLanguage::Kotlin, &user("JavaError")),
    ];
    let java = [unit("a/JavaError.java", AnalysisLanguage::Java, "public class JavaError extends Exception {}")];
    let rules: Vec<_> = selected().into_iter().filter(|rule| rule.id() == RULE).collect();
    let runs = run_by_project(&runner, &support, &kotlin, &java, &rules);
    let files: BTreeSet<&str> = runs.findings.iter().filter_map(|finding| finding.file()).collect();
    assert_eq!(files, BTreeSet::from(["a/JavaErrorUser.kt", "a/KotlinErrorUser.kt"]));
}
