use super::*;

// Tests run in parallel, so each call gets its own folder.
static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn tree(name: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("ward-parity-fx-{}-{n}-{name}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("clean");
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn put(dir: &Path, relative: &str, text: &str) {
    let path = dir.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn resources() -> PathBuf {
    let dir = tree("resources");
    put(&dir, "rules/java/a/violating.java", "class A {}");
    put(&dir, "rules/java/a/passing.java", "class B {}");
    put(&dir, "rules/java/a/expected.txt", "1:1\n\n");
    put(&dir, "rules/java/a/violating-small.java", "class C {}");
    put(&dir, "rules/java/a/expected-small.txt", "2:2\n");
    put(&dir, "rules/java/a/options-small.toml", "max = 3\n");
    put(
        &dir,
        "rules/java/a/filename-violating-small.txt",
        "src/C.java\nignored\n",
    );
    put(&dir, "rules/java/a/project/pom.xml", "<project/>");
    put(&dir, "rules/java/typed/violating.java", "class T {}");
    put(&dir, "rules/java/typed/types.json", "{}");
    put(&dir, "rules/python/g/violating.py", "x = 1");
    put(&dir, "rules/python/g/violating_other.py", "y = 2");
    put(&dir, "rules/python/g/expected.txt", "1:1\n");
    put(&dir, "rules/swift/s/violating.swift", "struct S {}");
    put(&dir, "rules/swift/s/expected.txt", "1:1\n");
    put(&dir, "rules/android/m/violating.xml", "<manifest/>");
    put(&dir, "rules/android/m/expected.txt", "1:1\n");
    put(&dir, "rules/openapi/o/violating.yaml", "openapi: 3.0.3");
    put(&dir, "rules/openapi/o/expected.txt", "1:1\n");
    put(&dir, "rules/secrets/k/violating.txt", "fake");
    put(&dir, "rules/secrets/k/expected.txt", "1:1\n");
    put(
        &dir,
        "rules/java/passing-project/passing.java",
        "class P {}",
    );
    put(
        &dir,
        "rules/java/passing-project/passing-project/x.java",
        "class X {}",
    );
    put(&dir, "rules/java/passing-project/expected.txt", "");
    put(
        &dir,
        "build-policy/node/minimum-build-tool-version/violating/package.json",
        "{}",
    );
    put(
        &dir,
        "build-policy/node/minimum-build-tool-version/violating/options.txt",
        "pnpm=9.0\nretries=2\nflag=true\n",
    );
    put(
        &dir,
        "build-policy/node/minimum-build-tool-version/violating/expected.txt",
        "package.json:3\n",
    );
    put(
        &dir,
        "build-policy/node/minimum-build-tool-version/passing/package.json",
        "{}",
    );
    put(
        &dir,
        "build-policy/maven-inventory/dependency-convergence/violating/pom.xml",
        "",
    );
    dir
}

#[test]
fn discovers_cases_skips_and_filters() {
    let dir = resources();
    let (cases, skipped) = discover(&dir, None);
    let labels: Vec<String> = cases
        .iter()
        .map(|c| format!("{}:{}", c.rule, c.label))
        .collect();
    assert!(labels.contains(&"java/a:violating".to_owned()));
    assert!(labels.contains(&"java/a:passing".to_owned()));
    assert!(labels.contains(&"java/a:violating-small".to_owned()));
    assert!(labels.contains(&"secrets/k:violating".to_owned()));
    assert!(
        labels.contains(&"build-policy/node/minimum-build-tool-version:passing".to_owned())
    );
    let reasons: Vec<&str> = skipped.iter().map(|s| s.reason).collect();
    assert!(reasons.contains(&NO_TYPE_FACTS) && reasons.contains(&NEEDS_MAVEN));
    let (only, none) = discover(&dir, Some("python/"));
    assert!(only.iter().all(|c| c.rule.starts_with("python/")) && none.is_empty());
}

#[test]
fn the_project_of_a_case_has_its_files_config_and_options() {
    let dir = resources();
    let (cases, _) = discover(&dir, Some("java/a"));
    let small = cases.iter().find(|c| c.label == "violating-small").unwrap();
    let work = tree("work");
    project_files(small, &work).unwrap();
    assert!(work.join("src/C.java").is_file() && work.join("pom.xml").is_file());
    let rules = fs::read_to_string(work.join("ward-rules.toml")).unwrap();
    assert!(
        rules.contains("include = [\"java.a\"]") && rules.contains("[rules.java.a]\nmax = 3")
    );
    assert_eq!(small.expected, vec!["2:2"]);
    assert!(!small.other_files.contains("src/C.java"));
    assert!(small.other_files.contains("pom.xml"));
}

#[test]
fn language_specific_setup() {
    let dir = resources();
    let work = tree("langs");
    for (filter, file, text) in [
        ("swift/s", "Package.swift", "PackageDescription"),
        ("android/m", "AndroidManifest.xml", "manifest"),
        ("openapi/o", "openapi.yaml", "openapi"),
    ] {
        let (cases, _) = discover(&dir, Some(filter));
        project_files(&cases[0], &work).unwrap();
        assert!(
            fs::read_to_string(work.join(file)).unwrap().contains(text),
            "{filter}"
        );
    }
    assert!(
        fs::read_to_string(work.join("ward.toml"))
            .unwrap()
            .contains("spec = \"openapi.yaml\"")
    );
    let (cases, _) = discover(&dir, Some("python/g"));
    assert!(
        cases[0]
            .files
            .iter()
            .any(|(name, _)| name == "violating_other.py")
    );
    let (cases, _) = discover(&dir, Some("secrets/k"));
    project_files(&cases[0], &work).unwrap();
    assert_eq!(
        fs::read_to_string(work.join("ward-rules.toml")).unwrap(),
        "version = 1\n"
    );
}

#[test]
fn build_policy_options_become_toml() {
    assert_eq!(
        build_options("pnpm=9.0\nretries=2\nflag=true\nnoequals\n"),
        "pnpm = \"9.0\"\nretries = 2\nflag = true\n"
    );
    let dir = resources();
    let (cases, _) = discover(&dir, Some("build-policy/node"));
    let violating = cases.iter().find(|c| c.label == "violating").unwrap();
    let work = tree("bp");
    project_files(violating, &work).unwrap();
    let rules = fs::read_to_string(work.join("ward-rules.toml")).unwrap();
    assert!(rules.contains("include = [\"build.minimum-build-tool-version\"]"));
    assert!(rules.contains("[rules.build.minimum-build-tool-version]\npnpm = \"9.0\""));
    assert!(!work.join("expected.txt").exists() && !work.join("options.txt").exists());
}

fn case_of(gate: Gate, group: &str, name: &str) -> Case {
    Case {
        gate,
        rule: format!("{group}/{name}"),
        label: "violating".into(),
        group: group.into(),
        name: name.into(),
        files: Vec::new(),
        generated: Vec::new(),
        other_files: BTreeSet::from(["B.java".into()]),
        options: String::new(),
        target: None,
        reading: Reading::Exact,
        expected: Vec::new(),
    }
}

#[test]
fn positions_read_the_rule_of_the_case_only() {
    let json = r#"{"checks":[{"status":"FAILED","findings":[
            {"rule":"ward:java/x","file":"A.java","line":2,"column":3},
            {"rule":"ward:java/x","file":"B.java","line":9,"column":9},
            {"rule":"ward:java/other","file":"A.java","line":5,"column":5},
            {"rule":"ward:build/x","file":"pom.xml","line":4}]}]}"#;
    assert_eq!(
        positions(json, &case_of(Gate::Rules, "java", "x")).unwrap(),
        vec!["2:3"]
    );
    let mut build = case_of(Gate::BuildPolicy, "build", "x");
    build.other_files = BTreeSet::new();
    assert_eq!(positions(json, &build).unwrap(), vec!["pom.xml:4"]);
}

#[test]
fn skips_example_rules_and_keeps_project_files_of_knip_rules() {
    let dir = tree("ex");
    put(
        &dir,
        "rules-examples/java.toml",
        "[[rules]]\nid = \"ward:java/example-x\"\n",
    );
    for rule in ["java/example-x", "javascript/knip-dependencies"] {
        put(&dir, &format!("rules/{rule}/violating.txt"), "x");
        put(&dir, &format!("rules/{rule}/project/package.json"), "{}");
    }
    let (cases, skipped) = discover(&dir, None);
    assert_eq!(skipped.len(), 1);
    assert_eq!(skipped[0].reason, TEST_ONLY);
    assert!(cases.iter().all(|c| c.name.starts_with("knip-")));
    assert!(cases.iter().all(|c| c.other_files.is_empty()));
    let json = r#"{"checks":[{"status":"FAILED","findings":[
            {"rule":"ward:java/x","file":"A.java","line":2,"column":3},
            {"rule":"ward:java/x","file":"Package.swift","line":3,"column":1}]}]}"#;
    let mut case = case_of(Gate::Rules, "java", "x");
    case.generated = vec![("Package.swift".into(), String::new())];
    assert_eq!(positions(json, &case).unwrap(), vec!["2:3"]);
    case.generated = Vec::new();
    case.other_files = BTreeSet::new();
    assert_eq!(positions(json, &case).unwrap().len(), 2);
}

#[test]
fn positions_report_an_execution_error_and_bad_output() {
    let case = case_of(Gate::Rules, "java", "x");
    let error = r#"{"checks":[{"status":"EXECUTION_ERROR","summary":"boom"}]}"#;
    assert!(positions(error, &case).unwrap_err().contains("boom"));
    assert!(
        positions("not json", &case)
            .unwrap_err()
            .starts_with("not JSON")
    );
    assert!(
        positions(r#"{"error":"no config"}"#, &case)
            .unwrap_err()
            .contains("no config")
    );
}

#[test]
fn positions_are_compared_sorted() {
    let list = |items: &[&str]| items.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert!(same_positions(
        &list(&["2:5", "1:1"]),
        &list(&["1:1", "2:5"])
    ));
    assert!(!same_positions(&list(&["1:1"]), &list(&["1:1", "1:1"])));
}

#[test]
fn a_program_that_cannot_start_is_a_mismatch_that_names_why() {
    let dir = resources();
    let ward = Ward::parse("/nonexistent/ward").unwrap();
    let mut out = Vec::new();
    assert!(!run(&ward, &dir, Some("java/a"), &[], 2, &mut out));
    let text = String::from_utf8(out).unwrap();
    assert!(
        text.contains("cannot analyse: cannot start ") && text.contains("nonexistent"),
        "{text}"
    );
    assert!(text.contains("rule(s) with a mismatch"));
}

#[test]
fn a_listed_difference_is_intended_and_a_listed_case_that_agrees_is_stale() {
    let (cases, _) = discover(&resources(), Some("java/a"));
    let entry = |rule: &str, label: &str| Intended {
        project: rule.to_owned(),
        location: label.to_owned(),
        reason: "why".to_owned(),
    };
    let intended = [entry("java/a", "violating"), entry("java/a", "passing"), entry("python/g", "violating")];
    let differing = Mismatch {
        rule: "java/a".to_owned(),
        label: "violating".to_owned(),
        expected: vec!["1:1".to_owned()],
        found: Ok(Vec::new()),
        judged: Vec::new(),
    };
    assert_eq!(entry_of(&intended, &differing).map(|e| e.location.as_str()), Some("violating"));
    let unlisted = Mismatch { label: "violating-small".to_owned(), ..differing };
    assert!(entry_of(&intended, &unlisted).is_none());
    let listed = [Mismatch { label: "violating".to_owned(), ..unlisted }];
    let stale = stale_entries(&intended, &cases, &listed);
    // python/g did not run in this call, so it is not judged; java/a passing ran and agreed.
    assert_eq!(stale.iter().map(|e| (e.project.as_str(), e.location.as_str())).collect::<Vec<_>>(), vec![("java/a", "passing")]);
}

fn lines(list: &[&str]) -> Vec<String> {
    list.iter().map(|line| (*line).to_owned()).collect()
}

fn agrees(reading: Reading, expected: &[&str], found: &[&str]) -> bool {
    let mut case = case_of(Gate::Rules, "java", "x");
    case.reading = reading;
    case.expected = lines(expected);
    same_positions(&compared(&case, &lines(found)), &case.expected)
}

#[test]
fn a_low_line_agrees_with_a_low_finding_and_a_plain_line_with_a_high_one() {
    assert!(agrees(Reading::Exact, &["12:5:low", "3:1"], &["3:1", "12:5:low"]));
    assert!(!agrees(Reading::Exact, &["12:5:low"], &["12:5"]));
    assert!(!agrees(Reading::Exact, &["12:5"], &["12:5:low"]));
    assert!(!agrees(Reading::Exact, &["2:2", "2:2"], &["2:2", "2:2:low"]));
}

#[test]
fn a_wrong_certainty_names_the_place_and_both_certainties() {
    let said = |expected: &[&str], found: &[&str]| wrong_certainties(&lines(expected), &lines(found));
    assert_eq!(said(&["12:5"], &["12:5:low"]), ["12:5: expected high certainty, found low certainty"]);
    assert_eq!(said(&["12:5:low"], &["12:5"]), ["12:5: expected low certainty, found high certainty"]);
    assert_eq!(said(&["2:2", "2:2"], &["2:2:low", "2:2"]), ["2:2: expected high and high certainty, found high and low certainty"]);
    assert!(said(&["12:5:low"], &["12:5:low"]).is_empty());
    // A place that is missing or extra is no matter of certainty.
    assert!(said(&["1:1"], &["9:9:low"]).is_empty());
}

#[test]
fn a_language_whose_tests_count_high_findings_leaves_the_low_ones_out() {
    assert!(agrees(Reading::HighOnly, &["1:1"], &["1:1", "2:2:low"]));
    assert!(!agrees(Reading::HighOnly, &["1:1"], &["1:1:low"]));
}

#[test]
fn a_language_whose_tests_compare_places_takes_either_certainty_for_a_plain_line() {
    assert!(agrees(Reading::AnyOnPlain, &["1:1"], &["1:1:low"]));
    assert!(agrees(Reading::AnyOnPlain, &["1:1:low"], &["1:1:low"]));
    assert!(!agrees(Reading::AnyOnPlain, &["1:1:low"], &["1:1"]));
}

#[test]
fn each_language_reads_certainty_as_its_fixture_tests_do() {
    let dir = tree("readings");
    put(&dir, "expected.txt", "1:1\n");
    put(&dir, "expected-low.txt", "2:2\n");
    let read = |language, kind, typed| {
        let found = wanted(language, &dir, kind, "", typed);
        (found.reading, found.lines)
    };
    let both = lines(&["1:1", "2:2:low"]);
    assert_eq!(read("csharp", "violating", true), (Reading::Exact, lines(&["1:1"])));
    assert_eq!(read("swift", "violating", false), (Reading::Exact, both.clone()));
    assert_eq!(read("swift", "passing", false), (Reading::HighOnly, Vec::new()));
    assert_eq!(read("typescript", "violating", false), (Reading::Exact, both));
    assert_eq!(read("javascript", "passing", false), (Reading::Exact, Vec::new()));
    assert_eq!(read("kotlin", "violating", false).0, Reading::HighOnly);
    assert_eq!(read("java", "violating", true).0, Reading::HighOnly);
    assert_eq!(read("java", "violating", false).0, Reading::AnyOnPlain);
    assert_eq!(read("rust", "violating", false).0, Reading::AnyOnPlain);
}

#[test]
fn positions_carry_the_certainty_and_include_what_the_project_suppressed() {
    let json = r#"{"checks":[{"status":"PASSED",
            "findings":[{"rule":"ward:java/x","file":"A.java","line":2,"column":3,"certainty":"low"}],
            "suppressedByProject":[{"rule":"ward:java/x","file":"A.java","line":4,"column":1,"certainty":"high"}]}]}"#;
    assert_eq!(positions(json, &case_of(Gate::Rules, "java", "x")).unwrap(), ["2:3:low", "4:1"]);
}

#[test]
fn the_second_report_of_a_java_flow_at_its_sink_is_left_out() {
    let json = r#"{"checks":[{"status":"FAILED","findings":[
            {"rule":"ward:java/x","file":"A.java","line":2,"column":3,"path":[{"message":"source: s"}]},
            {"rule":"ward:java/x","file":"A.java","line":9,"column":1,"path":[{"message":"source: s (passed by A.b)"}]}]}]}"#;
    assert_eq!(positions(json, &case_of(Gate::Rules, "java", "x")).unwrap(), ["2:3"]);
}

#[test]
fn a_node_rule_may_report_on_a_manifest_and_not_on_another_source() {
    let files: Vec<(String, PathBuf)> = ["package.json", "src/b.ts", "c.vue"]
        .map(|name| (name.to_owned(), PathBuf::new()))
        .into();
    assert_eq!(other_files("typescript", &files), BTreeSet::from(["src/b.ts".to_owned(), "c.vue".to_owned()]));
    assert_eq!(other_files("java", &files).len(), 3);
}
