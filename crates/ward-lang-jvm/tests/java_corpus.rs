//! The Java rules of the `strict` preset and every Java security rule over the eight pinned corpora
//! (Commons Lang, PetClinic, Spring Data Examples, RuoYi, mall, eladmin, jsoup and PetClinic Microservices), compared with the
//! committed per-rule counts of `testdata/benchmark/java-corpus-report.txt`, as
//! `JavaCorpusSmokeTest` runs them: one run over every file (the rules that need
//! them run over the native type facts of the JDK classes, as the gate gives them without a `java-classpath`; without a JDK they are listed as not run), each finding counted once per line. The report holds the totals of
//! all eight projects, so the test runs all eight; it compares every line but the `#` header.
//! It also fails when a file is left without analysis, when a label names no finding, when a finding of the
//! seeded sample of 20 per rule has no label, when a label has no reason, when a finding labelled fp is
//! not listed in `java-corpus-approximations.txt` and when a rule is below its precision minimum
//! (`tests/support/precision.rs` of `ward-analysis-engine`).
//!
//! Skipped unless `WARD_CORPUS_JAVA` is set. The sources sit in the folder `target/corpus/out/java`
//! of the repository (see `ward-frontend/tests/java_corpus.rs`):
//!
//! ```text
//! WARD_CORPUS_JAVA=1 cargo test --release -p ward-lang-jvm --test java_corpus -- --nocapture
//! ```

mod corpus_shared;

use corpus_shared::{
    Corpus, Outcome, SECURITY, engine_over, failed_files, only, print_findings, print_rule_errors, repository,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage};
use ward_analysis_engine::application::rule::FrontendSupport;
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::application::JVM_RULE_FILES;
use ward_lang_jvm::application::checks::java_providers;
use ward_lang_jvm::domain::types::JavaTypeFacts;
use ward_lang_jvm::infrastructure::support::java_support;
use ward_lang_jvm::infrastructure::types::jdk_for_release;

const DIFFERENTIAL: [&str; 7] = ["ruoyi", "mall", "eladmin", "ktor-samples", "fastapi-template", "nest", "vapor"];
/// Rules added after the committed report was written (the Java commit that added them did not
/// regenerate it): the report does not list them, so the test leaves them out of the comparison.
const NOT_IN_REPORT: [&str; 1] = ["ward:java/inverted-length-guard"];
const CORPUS: Corpus = Corpus {
    variable: "WARD_CORPUS_JAVA",
    language: AnalysisLanguage::Java,
    name: "java",
    extension: "java",
    projects: &[
        ("commons-lang", "commons-lang-rel-commons-lang-3.22.0"),
        ("spring-petclinic", "spring-petclinic-500158f732419217507c7656904b8e6aa1bcc0d6"),
        ("spring-data-examples", "spring-data-examples-7747029e6157cb780862826b6ae87c88d7a4df3c"),
        ("ruoyi", "RuoYi-4.8.3"),
        ("mall", "mall-1.0.3"),
        ("eladmin", "eladmin-2.7"),
        ("jsoup", "jsoup-jsoup-1.24.1"),
        ("spring-petclinic-microservices", "spring-petclinic-microservices-4.2.0"),
    ],
};

fn rule_files() -> Vec<PathBuf> {
    JVM_RULE_FILES
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| !name.contains("/kotlin/") && !name.starts_with("rules/modifiers/"))
        .map(|name| repository().join("crates/ward-lang-jvm/resources").join(name))
        .collect()
}

/// The Java rules of the strict preset and the Java security rules, in id order.
fn selected() -> Vec<RuleDefinition> {
    CORPUS.selected(&rule_files(), |rule| !NOT_IN_REPORT.contains(&rule.id()))
}

/// An engine over the Java frontend and its control flow. As the gate does for a project with no
/// `java-classpath`, it gives the frontend the native type facts over the JDK classes; the corpora
/// hold no build output, so no library jars are known and the release is the JDK's own.
/// Without a JDK there are no facts and the rules that need them are not run.
fn engine() -> (ward_analysis_engine::application::rule::RuleEngine, Vec<FrontendSupport>) {
    let support = java_support(Arc::new(JavaFrontend));
    let support = match jdk_for_release(None) {
        Some(jdk) => support.with_type_facts(Arc::new(JavaTypeFacts::new(jdk, Arc::new(KotlinFrontend)))),
        None => support,
    };
    (engine_over(java_providers(), "java.toml"), vec![support])
}

/// One project: the findings per rule and certainty, no comparison with the report.
fn print_project_summary(findings: &[AnalysisFinding]) {
    let mut counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for f in findings {
        *counts.entry((f.rule_id().to_owned(), f.certainty().key().to_owned())).or_default() += 1;
    }
    let total = counts.values().sum::<usize>();
    let low: usize = counts.iter().filter(|((_, certainty), _)| certainty == "low").map(|(_, n)| n).sum();
    eprintln!("PROJECT findings {total} | low {low} | rules with a finding {}", counts.keys().map(|k| &k.0).collect::<BTreeSet<_>>().len());
    let mut top: Vec<_> = counts.iter().collect();
    top.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    top.iter().take(8).for_each(|((rule, certainty), n)| eprintln!("PROJECT {n} {rule} {certainty}"));
}

/// The row of a report line: what comes before its findings.
fn row_key(line: &str) -> String {
    line.split(" | findings").next().unwrap_or_default().to_owned()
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
    let units = CORPUS.sources(std::env::var("WARD_CORPUS_PROJECT").ok().as_deref());
    let (runner, frontends) = engine();
    // Without facts a rule that reads types reports nothing, which says nothing about the rule.
    // Its row is `not run`, as the header says.
    let has_facts = frontends.iter().all(|support| support.type_facts().is_some());
    let typed: BTreeSet<String> = rules.iter().filter(|rule| !has_facts && rule.capability() == RuleCapability::Types).map(|rule| rule.id().to_owned()).collect();
    let runnable: Vec<RuleDefinition> = rules.iter().filter(|rule| !typed.contains(rule.id())).cloned().collect();
    let result = runner.run(&units, &frontends, &runnable);
    let project = runner.run_project(&units, &frontends, &runnable);
    eprintln!("run: {} files, {:.1}s", units.len(), start.elapsed().as_secs_f64());
    print_rule_errors(&result);
    let findings: Vec<AnalysisFinding> = result.findings().iter().chain(&project).cloned().collect();
    if std::env::var_os("WARD_CORPUS_PROJECT").is_some() {
        print_project_summary(&findings);
        return;
    }
    if std::env::var_os("WARD_CORPUS_RULE").is_some() {
        print_findings(&findings);
        return;
    }
    let gated = CORPUS.gate(findings, &runnable);
    let (found, low) = corpus_shared::precision::found_places(gated.iter());
    CORPUS.dump_places(&found, &low);
    let failed = failed_files(&result);
    // A finding of another rule in a differential project needs no label: its report shows a human the change.
    let security: BTreeSet<&str> = rules.iter().filter(|rule| rule.category() == SECURITY).map(RuleDefinition::id).collect();
    let outcome = Outcome { units: &units, rules: &rules, failed: &failed, not_run: &typed, gated: &gated };
    CORPUS.assert_report(&outcome, row_key, |place| {
        security.contains(place.0.as_str()) || !DIFFERENTIAL.iter().any(|project| place.1.starts_with(&format!("{project}/")))
    });
}
