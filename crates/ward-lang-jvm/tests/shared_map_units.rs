//! The findings are low, which the fixture run of a rule that reads types leaves out, so both
//! fixtures of the rule are read here.
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::checks::concurrency::shared_maps::use_concurrent_hash_map;

fn lines(source: &str) -> Vec<usize> {
    let unit = SourceUnit::new("Sample.java", AnalysisLanguage::Java, source).expect("unit");
    let tree = JavaFrontend.parse(&unit).tree;
    use_concurrent_hash_map()(&tree, &unit).iter().map(|hit| hit.span.start_line()).collect()
}

#[test]
fn every_map_of_the_violating_fixture_is_reported() {
    let source = include_str!("../../../testdata/rules/java/use-concurrent-hash-map/violating.java");
    let declared: Vec<usize> = source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.trim_start().starts_with("private") && line.contains("Map<") && line.contains("new HashMap"))
        .map(|(at, _)| at + 1)
        .collect();
    assert_eq!(declared, lines(source));
}

#[test]
fn no_map_of_the_passing_fixture_is_reported() {
    let source = include_str!("../../../testdata/rules/java/use-concurrent-hash-map/passing.java");
    assert_eq!(Vec::<usize>::new(), lines(source));
}

#[test]
fn a_lock_type_of_the_file_is_no_lock_of_the_jdk() {
    let source = include_str!("../../../testdata/rules/java/use-concurrent-hash-map/violating-own-lock.java");
    assert_eq!(1, lines(source).len());
}

#[test]
fn a_lock_type_imported_by_wildcard_is_one_of_the_jdk() {
    let source = include_str!("../../../testdata/rules/java/use-concurrent-hash-map/passing-wildcard.java");
    assert_eq!(Vec::<usize>::new(), lines(source));
}

#[test]
fn each_class_body_answers_for_its_own_instance_maps() {
    let source = "class Shared {
    private final Map<String, String> first = new HashMap<>();
    private final Map<String, String> second = new HashMap<>();
    synchronized void stop() {}
    void add(String k) { first.put(k, k); second.put(k, k); }
}
class Alone {
    private final Map<String, String> third = new HashMap<>();
    void add(String k) { third.put(k, k); }
}
";
    assert_eq!(vec![2, 3], lines(source));
}
