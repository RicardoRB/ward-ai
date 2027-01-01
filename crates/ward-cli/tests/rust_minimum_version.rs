//! A Rust rule reports unless the package states a `rust-version` older than the form it advises
//! (#1415). Every rule with such a version runs on its own violating fixture in a package one
//! release below it, at it, above it and with none stated.
#![forbid(unsafe_code)]

#[path = "support/copy_tree.rs"]
mod copy_tree;

use copy_tree::copy_tree;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Each rule with one version, and the minor release of Rust 1 that its documentation gives it.
const RULES: &[(&str, u32)] = &[
    ("allow-attributes", 81),
    ("borrow-as-ptr", 82),
    ("drain-collect", 40),
    ("manual-ignore-case-cmp", 23),
    ("manual-ilog2", 67),
    ("manual-is-multiple-of", 87),
    ("manual-main-separator-str", 68),
    ("manual-option-zip", 46),
    ("ptr-cast-constness", 65),
    ("seek-to-start-instead-of-rewind", 55),
    ("allow-attributes-without-reason", 81),
    ("almost-complete-range", 26),
    ("cast-abs-to-unsigned", 51),
    ("checked-conversions", 34),
    ("cloned-instead-of-copied", 36),
    ("deprecated-cfg-attr", 30),
    ("err-expect", 17),
    ("filter-map-next", 30),
    ("if-then-some-else-none", 50),
    ("index-refutable-slice", 42),
    ("io-other-error", 74),
    ("legacy-numeric-constants", 43),
    ("manual-abs-diff", 60),
    ("manual-bits", 53),
    ("manual-c-str-literals", 77),
    ("manual-clamp", 50),
    ("manual-div-ceil", 73),
    ("manual-flatten", 29),
    ("manual-hash-one", 71),
    ("manual-is-ascii-check", 24),
    ("manual-is-variant-and", 70),
    ("manual-isolate-lowest-one", 97),
    ("manual-let-else", 65),
    ("manual-midpoint", 85),
    ("manual-non-exhaustive", 40),
    ("manual-noop-waker", 85),
    ("manual-option-as-slice", 75),
    ("manual-range-contains", 35),
    ("manual-rem-euclid", 38),
    ("manual-repeat-n", 82),
    ("manual-slice-fill", 50),
    ("manual-split-once", 52),
    ("manual-str-repeat", 16),
    ("manual-strip", 45),
    ("manual-take", 40),
    ("manual-try-fold", 27),
    ("map-with-unused-argument-over-ranges", 28),
    ("match-like-matches-macro", 42),
    ("mem-replace-option-with-some", 31),
    ("mem-replace-with-default", 40),
    ("non-std-lazy-statics", 80),
    ("nonnull-unchecked-on-box-ptr", 26),
    ("option-as-ref-deref", 40),
    ("ptr-as-ptr", 38),
    ("redundant-field-names", 17),
    ("redundant-static-lifetimes", 17),
    ("seek-from-current", 51),
    ("tuple-array-conversions", 71),
    ("unchecked-time-subtraction", 34),
    ("unnested-or-patterns", 53),
    (UNUSED_TRAIT_NAMES, 33),
    ("use-self", 16),
];

/// It reads the compiler's facts, so it has a test of its own.
const UNUSED_TRAIT_NAMES: &str = "unused-trait-names";

/// The rules whose forms came in different releases: the rule, one line of code and the minor
/// release it needs, 0 for a form as old as the language.
const FORMS: &[(&str, &str, u32)] = &[
    ("approx-constant", "pub fn a() -> f64 { 6.2832 }", 47),
    ("approx-constant", "pub fn b() -> f64 { 3.14159 }", 0),
    ("assigning-clones", "pub fn a(out: &mut String, s: &str) { *out = s.to_owned(); }", 63),
    ("assigning-clones", "pub fn b(out: &mut String, s: &String) { *out = s.clone(); }", 0),
    ("question-mark", "pub fn a(x: Option<u8>) -> Option<u8> { let y = match x { Some(y) => y, None => return None }; Some(y) }", 22),
    ("question-mark", "pub fn b(x: Result<u8, u8>) -> Result<u8, u8> { let y = match x { Ok(y) => y, Err(e) => return Err(e) }; Ok(y) }", 13),
    ("unnecessary-lazy-evaluations", "pub fn a(x: bool) -> Option<u8> { x.then(|| 1) }", 62),
    ("unnecessary-lazy-evaluations", "pub fn b(x: Option<u8>) -> u8 { x.unwrap_or_else(|| 1) }", 0),
    ("from-over-into", "pub struct A; impl Into<String> for A { fn into(self) -> String { String::new() } }", 0),
    ("from-over-into", "pub struct B; impl Into<Vec<u8>> for Elsewhere { fn into(self) -> Vec<u8> { Vec::new() } }", 0),
    ("from-over-into", "pub struct C; impl Into<u64> for &C { fn into(self) -> u64 { 0 } }", 0),
    ("from-over-into", "pub struct D; impl Into<D> for u32 { fn into(self) -> D { D } }", 0),
    ("from-over-into", "pub struct E<T>(T); impl<T> Into<Vec<T>> for E<T> { fn into(self) -> Vec<T> { vec![self.0] } }", 41),
    ("from-over-into", "pub struct F<T>(T); pub struct G<T>(T); impl<T> Into<G<T>> for F<T> { fn into(self) -> G<T> { G(self.0) } }", 0),
    ("manual-inspect", "pub fn a(x: Option<u8>) -> Option<u8> { x.map(|v| { drop(v); v }) }", 76),
    ("manual-inspect", "pub fn b(x: Result<u8, u8>) -> Result<u8, u8> { x.map_err(|v| { drop(v); v }) }", 76),
    ("manual-inspect", "pub fn c(x: Vec<u8>) -> Vec<u8> { x.into_iter().map(|v| { drop(v); v }).collect() }", 0),
    ("manual-inspect", "pub fn d(x: &[u8]) -> usize { x.iter().filter(|v| **v > 1).map(|v| { drop(v); v }).count() }", 0),
    ("manual-inspect", "pub fn e() -> usize { (0..9).map(|v| { drop(v); v }).count() }", 0),
    ("manual-rem-euclid", "pub static C: fn(i32) -> i32 = |n: i32| ((n % 12) + 12) % 12;", 38),
    ("manual-range-contains", "pub static R: fn(u16) -> bool = |p: u16| p >= 1024 && p <= 49151;", 35),
    ("unnecessary-map-or", "pub fn a(x: Option<u8>) -> bool { x.map_or(false, |v| v > 3) }", 70),
    ("unnecessary-map-or", "pub fn b(x: Option<u8>) -> bool { x.map_or(true, |v| v > 3) }", 82),
    ("duration-suboptimal-units", "pub fn a() -> std::time::Duration { std::time::Duration::from_secs(3600) }", 91),
    ("duration-suboptimal-units", "pub fn b() -> std::time::Duration { std::time::Duration::from_millis(5000) }", 0),
    ("option-as-ref-deref", "pub fn a(x: &Option<String>) -> Option<&str> { x.as_ref().map(String::as_str) }", 40),
    ("option-as-ref-deref", "pub fn b(x: &Result<String, u8>) -> Result<&str, &u8> { x.as_ref().map(String::as_str) }", 47),
    ("manual-rem-euclid", "pub fn a(n: i32) -> i32 { ((n % 12) + 12) % 12 }", 38),
    ("manual-rem-euclid", "pub const fn b(n: i32) -> i32 { ((n % 12) + 12) % 12 }", 52),
    ("iter-kv-map", "pub fn a(m: std::collections::HashMap<u8, u8>) -> Vec<u8> { m.into_iter().map(|(k, _)| k).collect() }", 54),
    ("iter-kv-map", "pub fn b(m: &std::collections::HashMap<u8, u8>) -> Vec<&u8> { m.iter().map(|(k, _)| k).collect() }", 0),
];

struct Project(PathBuf);

impl Project {
    fn empty() -> Project {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("ward-rust-version-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        Project(root)
    }

    /// A copy without the cache.
    fn cold(&self) -> Project {
        let copy = Project::empty();
        copy_tree(&self.0, &copy.0);
        copy
    }

    fn new(rules: &BTreeSet<&str>) -> Project {
        let project = Project::empty();
        project.write("ward.toml", "version = 2\n[checks.ward]\nuses = \"ward\"\n");
        let selected: Vec<String> = rules.iter().map(|rule| format!("\"rust.{rule}\"")).collect();
        project.write("ward-rules.toml", &format!("version = 1\n[select]\npreset = \"none\"\ninclude = [{}]\n", selected.join(", ")));
        project
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(path, text).expect("write");
    }

    /// A package in `folder` that states `rust_version`, or nothing, with `code` as its library.
    fn package(&self, folder: &str, rust_version: Option<&str>, code: &str) {
        let stated = rust_version.map(|version| format!("rust-version = {version}\n")).unwrap_or_default();
        let name = folder.replace('/', "-");
        self.write(&format!("{folder}/Cargo.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{stated}"));
        self.write(&format!("{folder}/src/lib.rs"), code);
    }

    /// The findings as `rule file line`, and the log.
    fn check(&self, more: &[&str]) -> (Vec<String>, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_ward"))
            .args(["check", "--max-findings", "all", "--show-low-confidence", "--verbose", "--format", "json", "-C"])
            .arg(&self.0)
            .args(more)
            .env("WARD_NO_UPDATE_CHECK", "1")
            .output()
            .expect("ward runs");
        let log = String::from_utf8_lossy(&output.stderr).into_owned();
        let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {log}"));
        let findings = report["checks"].as_array().expect("checks").iter().flat_map(|check| check["findings"].as_array().cloned().unwrap_or_default());
        let mut found: Vec<String> = findings
            .map(|finding| format!("{} {} {}", finding["rule"].as_str().unwrap_or_default().trim_start_matches("ward:rust/"), finding["file"].as_str().unwrap_or_default(), finding["line"]))
            .collect();
        found.sort();
        (found, log)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

fn testdata(rule: &str, file: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/rules/rust").join(rule).join(file);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn of_rule<'a>(found: &'a [String], rule: &str, folder: &str) -> Vec<&'a String> {
    let start = format!("{rule} {folder}/src/lib.rs ");
    found.iter().filter(|finding| finding.starts_with(&start)).collect()
}

#[test]
fn each_rule_reports_from_the_release_that_has_its_form_on() {
    let project = Project::new(&RULES.iter().map(|(rule, _)| *rule).collect());
    for (rule, minor) in RULES {
        let code = testdata(rule, "violating.rs");
        project.package(&format!("{rule}/below"), Some(&format!("\"1.{}\"", minor - 1)), &code);
        project.package(&format!("{rule}/at"), Some(&format!("\"1.{minor}\"")), &code);
        project.package(&format!("{rule}/above"), Some(&format!("\"1.{}.0\"", minor + 1)), &code);
        project.package(&format!("{rule}/none"), None, &code);
    }
    let (found, log) = project.check(&[]);
    let mut wrong = String::new();
    for (rule, _) in RULES.iter().filter(|(rule, _)| *rule != UNUSED_TRAIT_NAMES) {
        let expected = testdata(rule, "expected.txt").lines().filter(|line| !line.trim().is_empty()).count();
        let counts = ["below", "at", "above", "none"].map(|state| of_rule(&found, rule, &format!("{rule}/{state}")).len());
        if counts != [0, expected, expected, expected] {
            writeln!(wrong, "{rule}: below/at/above/none = {counts:?}, expected [0, {expected}, {expected}, {expected}]").expect("write");
        }
    }
    assert!(wrong.is_empty(), "{wrong}{log}");
}

#[test]
fn a_trait_imported_by_name_is_reported_from_the_release_that_can_import_it_anonymously() {
    let code = "use std::fmt::Write;\n\npub fn render() -> String {\n    let mut out = String::new();\n    let _ = write!(out, \"hello\");\n    out\n}\n";
    for (version, expected) in [(Some("\"1.32\""), 0), (Some("\"1.33\""), 1), (None, 1)] {
        let project = Project::new(&BTreeSet::from([UNUSED_TRAIT_NAMES]));
        project.package("p", version, code);
        let (found, log) = project.check(&[]);
        // The compiler's facts need the sources of the standard library.
        if log.contains("event=rust_facts_unavailable") {
            return;
        }
        assert_eq!(found.len(), expected, "{version:?}: {found:?}\n{log}");
    }
}

#[test]
fn each_form_reports_from_the_release_that_has_it_on() {
    let project = Project::new(&FORMS.iter().map(|(rule, ..)| *rule).collect());
    for (index, (_, code, minor)) in FORMS.iter().enumerate() {
        project.package(&format!("form{index}/none"), None, code);
        project.package(&format!("form{index}/at"), Some(&format!("\"1.{}\"", (*minor).max(12))), code);
        project.package(&format!("form{index}/below"), Some(&format!("\"1.{}\"", (*minor).max(13) - 1)), code);
    }
    let (found, log) = project.check(&[]);
    for (index, (rule, code, minor)) in FORMS.iter().enumerate() {
        let count = |state: &str| of_rule(&found, rule, &format!("form{index}/{state}")).len();
        let below = usize::from(*minor == 0);
        assert_eq!([count("none"), count("below")], [1, below], "{rule}: {code}\n{log}");
        assert_eq!(count("at"), 1, "{rule}: {code}\n{log}");
    }
}

#[test]
fn the_versioned_rules_are_the_listed_ones_and_none_is_a_security_rule() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ward-lang-rust/resources/rules");
    let mut pending = vec![folder];
    let mut versioned = BTreeMap::new();
    while let Some(path) = pending.pop() {
        if path.is_dir() {
            pending.extend(fs::read_dir(&path).expect("rules").map(|entry| entry.expect("entry").path()));
            continue;
        }
        let table: toml::Table = fs::read_to_string(&path).expect("rule file").parse().expect("toml");
        for rule in table.get("rules").and_then(toml::Value::as_array).into_iter().flatten() {
            if let Some(version) = rule.get("min-target-version").and_then(toml::Value::as_str) {
                assert_ne!(rule.get("category").and_then(toml::Value::as_str), Some("security"), "{:?}", rule.get("id"));
                versioned.insert(rule.get("id").and_then(toml::Value::as_str).expect("id").trim_start_matches("ward:rust/").to_owned(), version.to_owned());
            }
        }
    }
    let listed: BTreeMap<String, String> = RULES.iter().map(|(rule, minor)| ((*rule).to_owned(), format!("1.{minor}"))).collect();
    assert_eq!(versioned, listed);
}

const DIV_CEIL: &str = "pub fn pages(n: u32) -> u32 {\n    (n + 7 - 1) / 7\n}\n";
const INHERITS: &str = "{ workspace = true }";

fn workspace(project: &Project, version: &str) {
    let stated = if version.is_empty() { String::new() } else { format!("[workspace.package]\nrust-version = \"{version}\"\n") };
    project.write("Cargo.toml", &format!("[workspace]\nmembers = [\"m\", \"old\"]\n{stated}"));
}

#[test]
fn a_changed_manifest_is_applied_to_cached_findings_as_a_first_run_applies_it() {
    let project = Project::new(&BTreeSet::from(["manual-div-ceil"]));
    workspace(&project, "1.73");
    project.package("m", Some(INHERITS), DIV_CEIL);
    project.package("old", Some("\"1.60\""), "pub mod other;\n");
    let count = |step: &str, expected: usize| {
        let (found, log) = project.check(&[]);
        assert_eq!(found.len(), expected, "{step}: {found:?}\n{log}");
        let (cold, _) = project.cold().check(&[]);
        assert_eq!(found, cold, "{step}: warm and cold differ");
    };
    count("first run", 1);
    workspace(&project, "1.72");
    count("workspace value lowered", 0);
    workspace(&project, "1.80");
    count("workspace value raised", 1);
    workspace(&project, "");
    count("workspace value removed", 1);
    project.package("m", Some("\"1.60\""), DIV_CEIL);
    count("package value lowered", 0);
    project.package("m", None, DIV_CEIL);
    count("package value removed", 1);
    fs::remove_file(project.0.join("m/src/lib.rs")).expect("remove");
    project.write("old/src/other.rs", DIV_CEIL);
    count("file moved to an older package", 0);
    fs::remove_file(project.0.join("old/src/other.rs")).expect("remove");
    project.write("m/src/lib.rs", DIV_CEIL);
    count("and back", 1);
}

#[test]
fn a_workspace_root_named_by_path_gives_its_version() {
    let project = Project::new(&BTreeSet::from(["manual-div-ceil"]));
    project.write("ws/Cargo.toml", "[workspace]\nmembers = [\"../m\"]\n[workspace.package]\nrust-version = \"1.72\"\n");
    project.package("m", Some(&format!("{INHERITS}\nworkspace = \"../ws\"")), DIV_CEIL);
    let (found, log) = project.check(&[]);
    assert!(found.is_empty(), "{found:?}\n{log}");
}

#[test]
fn a_check_after_an_edit_of_the_manifest_applies_the_new_version() {
    let project = Project::new(&BTreeSet::from(["manual-div-ceil"]));
    project.write("ward.toml", "version = 2\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\", \"edit\"]\n");
    project.package("m", Some("\"1.73\""), DIV_CEIL);
    let edited = ["--profile", "edit", "--path", "m/Cargo.toml"];
    assert_eq!(project.check(&[]).0.len(), 1);
    project.package("m", Some("\"1.72\""), DIV_CEIL);
    let (found, log) = project.check(&edited);
    assert!(found.is_empty(), "{found:?}\n{log}");
    project.package("m", Some("\"1.73\""), DIV_CEIL);
    let (found, log) = project.check(&edited);
    assert_eq!(found.len(), 1, "{found:?}\n{log}");
}
