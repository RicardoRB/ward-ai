//! Given a second run on unchanged files, when `ward check` runs, then the result comes from the
//! cache without analysis and is identical.
use super::common::{FixedFrontend, MemoryCache, branch, engine, forbidden, leaf, support, unit};
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage::Python;
use ward_analysis_api::domain::port::AnalysisCache;
use ward_analysis_engine::infrastructure::cache::FileAnalysisCache;

fn frontend() -> Arc<FixedFrontend> {
    let tree = branch("file", vec![leaf("NAME", "x", 1, 1)]);
    Arc::new(
        FixedFrontend::default()
            .with("a.py", tree.clone(), vec![])
            .with("b.py", tree, vec![]),
    )
}

#[test]
fn the_second_run_reads_the_cache_parses_nothing_and_gives_the_same_result() {
    let frontend = frontend();
    let cache = MemoryCache::default();
    let units = [unit("a.py", Python, "x"), unit("b.py", Python, "x")];
    let rules = [forbidden("ward:python/names", Python, &["NAME"], "")];
    let supports = [support(Python, &frontend)];
    let first = super::common::run_cached(&engine(), &units, &supports, &rules, &cache, "0.13.0");
    assert_eq!((first.analyzed, first.cached), (2, 0));
    assert_eq!(frontend.parses(), 2);
    let second = super::common::run_cached(&engine(), &units, &supports, &rules, &cache, "0.13.0");
    assert_eq!((second.analyzed, second.cached), (0, 2));
    assert_eq!(frontend.parses(), 2, "a cached run analyses nothing");
    assert_eq!(second.result, first.result);
    assert_eq!(first.result.findings().len(), 2);
    assert_eq!(cache.len(), 3, "an outcome for each unit and the entry that lists their keys");
}

#[test]
fn a_run_found_whole_in_the_cache_writes_nothing_and_a_damaged_entry_is_analysed_again() {
    let frontend = frontend();
    let cache = MemoryCache::default();
    let units = [unit("a.py", Python, "x"), unit("b.py", Python, "x")];
    let rules = [forbidden("ward:python/names", Python, &["NAME"], "")];
    let supports = [support(Python, &frontend)];
    let run = || super::common::run_cached(&engine(), &units, &supports, &rules, &cache, "0.13.0");
    let first = run();
    assert_eq!(cache.writes(), 3, "an outcome for each unit and the entry of the run");
    let second = run();
    assert_eq!((second.analyzed, second.cached, cache.writes()), (0, 2, 3), "the entry of the run is read, nothing is written");
    cache.corrupt_all();
    let third = run();
    assert_eq!((third.analyzed, third.result), (2, first.result), "entries that do not parse are analysed again");
}

#[test]
fn a_changed_file_a_changed_rule_or_a_new_version_is_analysed_again() {
    let frontend = frontend();
    let cache = MemoryCache::default();
    let supports = [support(Python, &frontend)];
    let rules = [forbidden("ward:python/names", Python, &["NAME"], "")];
    let units = [unit("a.py", Python, "x")];
    drop(super::common::run_cached(&engine(), &units, &supports, &rules, &cache, "0.13.0"));
    let edited = [unit("a.py", Python, "x ")];
    assert_eq!(
        super::common::run_cached(&engine(), &edited, &supports, &rules, &cache, "0.13.0")
            .analyzed,
        1
    );
    let other = [forbidden(
        "ward:python/names",
        Python,
        &["NAME"],
        "text = \"y\"\n",
    )];
    assert_eq!(
        super::common::run_cached(&engine(), &units, &supports, &other, &cache, "0.13.0")
            .analyzed,
        1
    );
    assert_eq!(
        super::common::run_cached(&engine(), &units, &supports, &rules, &cache, "0.13.1")
            .analyzed,
        1
    );
}

#[test]
fn the_cache_of_0_12_is_not_read() {
    let dir = std::env::temp_dir().join(format!("ward-engine-cache-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    // A 0.12.x entry: the same key shape, a Java-era payload.
    std::fs::write(dir.join("0123456789abcdef.json"), "{\"findings\":[]}").expect("old entry");
    let cache = FileAnalysisCache::new(dir.join("rust-1"));
    assert_eq!(cache.read("0123456789abcdef"), None);
    cache.write("k", "v");
    assert_eq!(cache.read("k").as_deref(), Some("v"));
    assert!(dir.join("rust-1").join("k.json").is_file());
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn a_corrupt_entry_is_analysed_again() {
    let frontend = frontend();
    let cache = MemoryCache::default();
    let supports = [support(Python, &frontend)];
    let rules = [forbidden("ward:python/names", Python, &["NAME"], "")];
    let units = [unit("a.py", Python, "x")];
    drop(super::common::run_cached(&engine(), &units, &supports, &rules, &cache, "0.13.0"));
    cache.corrupt_all();
    let again = super::common::run_cached(&engine(), &units, &supports, &rules, &cache, "0.13.0");
    assert_eq!((again.analyzed, again.cached), (1, 0));
    assert_eq!(again.result.findings().len(), 1);
}

/// Type facts that count the prefetches asked of them, and record the units loaded ahead.
#[derive(Default)]
struct Prefetched(std::sync::atomic::AtomicUsize, std::sync::Mutex<Vec<usize>>);

impl ward_analysis_api::domain::port::TypeFacts for Prefetched {
    fn facts_in(
        &self,
        _: &ward_analysis_api::domain::ir::SourceUnit,
        _: Option<&ward_analysis_api::domain::ir::SyntaxNode>,
        _: &[ward_analysis_api::domain::ir::Span],
        _: &std::collections::BTreeSet<ward_analysis_api::domain::types::FactKind>,
    ) -> Arc<ward_analysis_api::domain::types::UnitTypeFacts> {
        Arc::default()
    }

    fn prefetch(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    fn load_ahead(&self, units: &[&ward_analysis_api::domain::ir::SourceUnit]) {
        self.1.lock().expect("lock").push(units.len());
    }
}

#[test]
fn facts_are_loaded_ahead_only_with_a_thread_to_spare_and_never_on_a_fully_cached_run() {
    use ward_analysis_engine::domain::rule::RuleCapability;
    let frontend = frontend();
    let facts = Arc::new(Prefetched::default());
    let supports = [support(Python, &frontend).with_type_facts(facts.clone())];
    let body = "check = \"forbidden-node\"\nkinds = [\"NAME\"]\nmessage = \"m\"\n";
    let rules = [ward_analysis_engine::domain::rule::RuleDefinition::new("ward:python/names", [Python], RuleCapability::Types, ward_analysis_api::domain::ir::AnalysisSeverity::Error, body).expect("rule")];
    let units = [unit("a.py", Python, "x"), unit("b.py", Python, "x")];
    let run = |threads, cache: &MemoryCache| {
        let limit = Arc::new(ward_analysis_api::domain::port::WorkLimit::new(threads).expect("limit"));
        drop(super::common::run_cached(&engine().with_work_limit(limit), &units, &supports, &rules, cache, "0"));
        facts.1.lock().expect("lock").drain(..).collect::<Vec<_>>()
    };
    assert_eq!(run(1, &MemoryCache::default()), Vec::<usize>::new(), "one thread loads after the preparation");
    let cache = MemoryCache::default();
    assert_eq!(run(2, &cache), [2], "every unit the run analyses is offered");
    assert_eq!(run(2, &cache), Vec::<usize>::new(), "a fully cached run loads nothing");
}

#[test]
fn the_shared_fact_work_starts_on_a_cache_miss_and_never_on_a_fully_cached_run() {
    use ward_analysis_engine::domain::rule::RuleCapability;
    let frontend = frontend();
    let facts = Arc::new(Prefetched::default());
    let cache = MemoryCache::default();
    let supports = [support(Python, &frontend).with_type_facts(facts.clone())];
    let body = "check = \"forbidden-node\"\nkinds = [\"NAME\"]\nmessage = \"m\"\n";
    let rules = [ward_analysis_engine::domain::rule::RuleDefinition::new("ward:python/names", [Python], RuleCapability::Types, ward_analysis_api::domain::ir::AnalysisSeverity::Error, body).expect("rule")];
    let units = [unit("a.py", Python, "x"), unit("b.py", Python, "x")];
    let count = || facts.0.load(std::sync::atomic::Ordering::SeqCst);
    drop(super::common::run_cached(&engine(), &units, &supports, &rules, &cache, "0"));
    assert_eq!(count(), 1, "the first run misses, so the facts prefetch before the rules ask");
    drop(super::common::run_cached(&engine(), &units, &supports, &rules, &cache, "0"));
    assert_eq!(count(), 1, "a fully cached run loads nothing");
    drop(super::common::run_cached(&engine(), &[unit("a.py", Python, "x "), unit("b.py", Python, "x")], &supports, &rules, &cache, "0"));
    assert_eq!(count(), 2, "one edited file misses and starts the facts");
}
