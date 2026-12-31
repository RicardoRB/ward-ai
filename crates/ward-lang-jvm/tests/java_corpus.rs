//! The Java rules of the `strict` preset and every Java security rule over the eight pinned corpora
//! (Commons Lang, PetClinic, Spring Data Examples, RuoYi, mall, eladmin, jsoup and PetClinic Microservices), compared with the
//! committed per-rule counts of `testdata/benchmark/java-corpus-report.txt`, as
//! `JavaCorpusSmokeTest` runs them, but one run per project: each project's rules get the native
//! type facts of its own Java and Kotlin files over the JDK classes, as the gate gives them without a
//! `java-classpath` (without a JDK the rules that need them are listed as not run), each finding
//! counted once per line. The report holds the totals of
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

use corpus_shared::{Corpus, Outcome, ProjectRuns, SECURITY, engine_over, only, print_findings, repository, run_by_project};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::FrontendSupport;
use ward_analysis_engine::domain::rule::RuleDefinition;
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
fn engine() -> (ward_analysis_engine::application::rule::RuleEngine, FrontendSupport) {
    let support = java_support(Arc::new(JavaFrontend));
    let support = match jdk_for_release(None) {
        Some(jdk) => support.with_type_facts(Arc::new(JavaTypeFacts::new(jdk, Arc::new(KotlinFrontend)))),
        None => support,
    };
    (engine_over(java_providers(), "java.toml"), support)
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
    top.iter().take(400).for_each(|((rule, certainty), n)| eprintln!("PROJECT {n} {rule} {certainty}"));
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
    let only_project = std::env::var("WARD_CORPUS_PROJECT").ok();
    let units = CORPUS.sources(only_project.as_deref());
    let kotlin = CORPUS.sources_of(AnalysisLanguage::Kotlin, "kt", only_project.as_deref());
    let (runner, support) = engine();
    // Without a JDK the rules that read types are not run and their rows say `not run`.
    let ProjectRuns { findings, failed, not_run } = run_by_project(&runner, &support, &units, &kotlin, &rules);
    eprintln!("run: {} files, {:.1}s", units.len(), start.elapsed().as_secs_f64());
    if std::env::var_os("WARD_CORPUS_PROJECT").is_some() {
        print_project_summary(&findings);
        return;
    }
    if std::env::var_os("WARD_CORPUS_RULE").is_some() {
        print_findings(&findings);
        return;
    }
    let gated = CORPUS.gate(findings, &rules);
    let (found, low) = corpus_shared::precision::found_places(gated.iter());
    CORPUS.dump_places(&found, &low);
    // A high finding of another rule in a differential project needs no label: its report shows a human the change.
    // A low one does, as in every project, or the low precision of a rule would not be measured.
    let security: BTreeSet<&str> = rules.iter().filter(|rule| rule.category() == SECURITY).map(RuleDefinition::id).collect();
    let outcome = Outcome { units: &units, rules: &rules, failed: &failed, not_run: &not_run, gated: &gated };
    CORPUS.assert_report(&outcome, row_key, |place| {
        security.contains(place.0.as_str()) || low.contains(place) || !DIFFERENTIAL.iter().any(|project| place.1.starts_with(&format!("{project}/")))
    });
}

/// Runs on every `cargo test`: the run of the corpus gives each project the types of its own Java
/// and Kotlin files (#1373).
#[test]
fn the_corpus_run_gives_each_project_the_types_of_its_own_files() {
    const RULE: &str = "ward:java/collection-incompatible-type";
    let (runner, support) = engine();
    let unit = |path: &str, language, text: &str| SourceUnit::new(path, language, text).expect("unit");
    // Each user can be judged only by a class that another file of project `a` declares.
    let user = |coin: &str| format!("class {coin}User {{ boolean f(java.util.List<{coin}> coins) {{ return coins.contains(\"x\"); }} }}");
    let java = [
        unit("a/JavaCoin.java", AnalysisLanguage::Java, "final class JavaCoin {}"),
        unit("a/JavaCoinUser.java", AnalysisLanguage::Java, &user("JavaCoin")),
        unit("a/KotlinCoinUser.java", AnalysisLanguage::Java, &user("KotlinCoin")),
        unit("b/JavaCoinUser.java", AnalysisLanguage::Java, &user("JavaCoin")),
        unit("b/KotlinCoinUser.java", AnalysisLanguage::Java, &user("KotlinCoin")),
    ];
    let kotlin = [unit("a/KotlinCoin.kt", AnalysisLanguage::Kotlin, "class KotlinCoin\n")];
    let rules: Vec<RuleDefinition> = selected().into_iter().filter(|rule| rule.id() == RULE).collect();
    let runs = run_by_project(&runner, &support, &java, &kotlin, &rules);
    let files: BTreeSet<&str> = runs.findings.iter().filter_map(|finding| finding.file()).collect();
    assert_eq!(files, BTreeSet::from(["a/JavaCoinUser.java", "a/KotlinCoinUser.java"]));
}
