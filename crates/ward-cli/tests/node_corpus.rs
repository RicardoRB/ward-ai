//! The TypeScript and JavaScript corpora of 0.12.x: the per-rule counts of `got-report.txt` and
//! `juice-shop-report.txt`, as `GotBenchmarkSmokeTest` and `JuiceShopBenchmarkSmokeTest` find them.
//! The engine is the one of the `ward` gate, with the Node dependency analysis, and counts one place
//! per rule, file and line, as `CorpusLabels.places` does.
//!
//! Skipped unless `WARD_CORPUS_GOT` or `WARD_CORPUS_JUICE_SHOP` is set. The corpora are the archives
//! that `testdata/corpus/fetch-corpora.sh` unpacks into `target/corpus/out`.
//! `WARD_CORPUS_RULES=a,b` limits a run to those rules (and skips the label check), and `WARD_CORPUS_DUMP` prints each place.
//! Each run also needs the seeded sample of every rule labelled in `<corpus>-labels.txt`, with the precision of its preset
//! (`tests/support/precision.rs` of `ward-analysis-engine`).
#![forbid(unsafe_code)]

#[path = "../../ward-analysis-engine/tests/support/precision.rs"]
mod precision;

#[path = "support/node_sources.rs"]
mod node_sources;

use precision::{found_places, label_problems, limit, read_corpus, rule_line};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_engine::domain::rule::{OptionValue, RuleDefinition, apply_options};
use ward_cli::application::analysis::DependencyAdapters;
use ward_cli::infrastructure::analysis::{NodeDependencyAdapters, bundled_toolkit};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The places per rule of `rules` over the corpus at `root`, after the labels of `<prefix>-labels.txt` are checked.
fn counts(root: &Path, rules: &[RuleDefinition], prefix: &str) -> BTreeMap<String, usize> {
    let units = node_sources::units(root, &|_| true);
    let toolkit = bundled_toolkit();
    let dependencies = NodeDependencyAdapters::default().for_project(root, &units);
    let frontends = node_sources::typed_frontends(&toolkit.frontends, root);
    let result = toolkit.engine.clone().with_dependencies(dependencies).run(&units, &frontends, rules);
    let places: BTreeSet<(String, String, usize)> = result
        .findings()
        .iter()
        .map(|f| (f.rule_id().to_owned(), f.file().unwrap_or_default().to_owned(), f.line().unwrap_or(0)))
        .collect();
    let (labels, approximations) = read_corpus(&repository().join("testdata/benchmark"), prefix);
    let (found, low) = found_places(result.findings());
    rules.iter().for_each(|rule| eprintln!("{}", rule_line(rule, &found, &low, &labels)));
    if std::env::var_os("WARD_CORPUS_RULES").is_none() {
        let unmet = label_problems(rules, &found, &low, &labels, &approximations, |_| true);
        assert!(unmet.is_empty(), "labels and precision: {unmet:#?}");
    }
    let dump = std::env::var_os("WARD_CORPUS_DUMP").is_some();
    let mut counts = BTreeMap::new();
    for (rule, file, line) in places {
        if dump {
            eprintln!("{rule} {file}:{line}");
        }
        *counts.entry(rule).or_insert(0) += 1;
    }
    eprintln!("{}: {} files", root.display(), units.len());
    counts
}

/// The TypeScript and JavaScript rules of the catalog, limited by `WARD_CORPUS_RULES`.
fn rules() -> Vec<RuleDefinition> {
    let only: Vec<String> = std::env::var("WARD_CORPUS_RULES").map(|v| v.split(',').map(str::to_owned).collect()).unwrap_or_default();
    let catalog = bundled_toolkit()
        .catalog
        .into_iter()
        .filter(|rule| rule.id().starts_with("ward:typescript/") || rule.id().starts_with("ward:javascript/"))
        .filter(|rule| only.is_empty() || only.iter().any(|id| id == rule.id()))
        .collect();
    limit(catalog)
}

/// The `rule | findings N` lines of a committed report, rules without findings or not run left out.
fn reported(name: &str, rules: &[RuleDefinition]) -> BTreeMap<String, usize> {
    let text = fs::read_to_string(repository().join("testdata/benchmark").join(name)).expect("report");
    let ids: BTreeSet<&str> = rules.iter().map(RuleDefinition::id).collect();
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split(" | ");
            let mut id = parts.next()?.trim().to_owned();
            if id == "security" {
                id = parts.next()?.trim().to_owned();
            }
            let count: usize = parts.next()?.trim().strip_prefix("findings ")?.parse().ok()?;
            (count > 0 && ids.contains(id.as_str())).then_some((id, count))
        })
        .collect()
}

fn assert_same(found: &BTreeMap<String, usize>, reported: &BTreeMap<String, usize>) {
    let expected = reported;
    let ids: BTreeSet<&String> = found.keys().chain(expected.keys()).collect();
    let differ: Vec<String> = ids
        .into_iter()
        .filter_map(|id| {
            let (now, then) = (found.get(id).copied().unwrap_or(0), expected.get(id).copied().unwrap_or(0));
            (now != then).then(|| format!("{id}: {now} (0.12.x {then})"))
        })
        .collect();
    assert!(differ.is_empty(), "{} rules differ:\n{}", differ.len(), differ.join("\n"));
}

/// Every TypeScript and JavaScript rule, with its default options, over got v16.2.0.
#[test]
fn got_gives_the_committed_counts() {
    if std::env::var_os("WARD_CORPUS_GOT").is_none() {
        return;
    }
    let rules = rules();
    let found = counts(&repository().join("target/corpus/out/got/got-16.2.0"), &rules, "got");
    assert_same(&found, &reported("got-report.txt", &rules));
}

/// Every TypeScript and JavaScript security rule, with `min-confidence = possible` where the rule
/// has it, over OWASP Juice Shop v20.4.0. The code-fix fragments that do not parse count as files
/// not analysed, not as findings: 30 files of `data/static/codefixes/`, pieces cut out of a class or
/// an object literal. 0.12.x reports 30 files not analysed too, and every other fragment of that
/// folder gives the tree of 0.12.x here, so the count must equal the report's.
#[test]
fn juice_shop_gives_the_committed_counts() {
    if std::env::var_os("WARD_CORPUS_JUICE_SHOP").is_none() {
        return;
    }
    let possible = vec![("min-confidence".to_owned(), OptionValue::Text("possible".to_owned()))];
    let rules: Vec<RuleDefinition> = rules()
        .into_iter()
        .filter(|rule| rule.category() == "security")
        .map(|rule| {
            if rule.options().iter().any(|option| option.name() == "min-confidence") {
                apply_options(&rule, &possible).expect("min-confidence")
            } else {
                rule
            }
        })
        .collect();
    let mut found = counts(&repository().join("target/corpus/out/juice/juice-shop-20.4.0"), &rules, "juice-shop");
    let not_analysed = found.remove("syntax").unwrap_or(0);
    let header = fs::read_to_string(repository().join("testdata/benchmark/juice-shop-report.txt")).expect("report");
    assert!(header.contains(&format!("not analysed (syntax errors) {not_analysed}\n")), "{not_analysed} files not analysed");
    assert_same(&found, &reported("juice-shop-report.txt", &rules));
}
