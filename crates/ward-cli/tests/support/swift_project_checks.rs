//! The warm and cold runs of the Swift project checks after edits of what another file does or
//! declares.
use crate::configuration;
use crate::edited_project::Project;

/// Runs `rule` on the two files, then gives the second file each text in turn and compares the
/// warm run with a cold one. The first file has a finding when the text says so.
fn other_file_edits(rule: &str, (path, text): (&str, &str), other: &str, edits: &[(&str, bool)]) {
    let warm = Project::new(&[(path, text), (other, edits[0].0)]);
    for (file, configured) in &configuration("**/*.swift", rule) {
        warm.write(file, configured);
    }
    for (step, reported) in edits {
        warm.write(other, step);
        let (found, _) = warm.check();
        assert_eq!(found, warm.cold().check().0, "{step}: warm and cold differ");
        assert_eq!(!found.is_empty(), *reported, "{step}: {found:?}");
    }
}

#[test]
fn swift_function_used_as_a_value_in_another_file_is_part_of_the_cache_key() {
    let jobs = ("Jobs.swift", "struct Jobs {\n    static func load() async {}\n}\n");
    let calls = "func start() async {\n    await Jobs.load()\n}\n";
    let passes = "func start() {\n    run(Jobs.load)\n}\n";
    other_file_edits("swift.async-without-await", jobs, "User.swift", &[(calls, true), (passes, false), (calls, true), (passes, false)]);
}

#[test]
fn swift_setter_requirement_in_another_file_is_part_of_the_cache_key() {
    let badge = ("Badge.swift", "struct Badge: Titled {\n    var title: String {\n        get { \"\" }\n        set {}\n    }\n}\n");
    let reads = "protocol Titled {\n    var title: String { get }\n}\n";
    let asks = "protocol Titled {\n    var title: String { get set }\n}\n";
    other_file_edits("swift.unused-setter-value", badge, "Titled.swift", &[(reads, true), (asks, false), (reads, true), (asks, false)]);
}

/// Five files whose findings, one rule each, depend on what another file declares.
const SWIFT_FACTS: [(&str, &str); 5] = [
    ("Api.swift", "typealias Handler = () -> Void\nfunc show(_ a: Int, style: Handler? = nil, then: () -> Void) {}\n"),
    ("Asks.swift", "protocol Titled {\n    var title: String { get set }\n}\nprotocol Loading {\n    func fetch() async\n}\nclass BaseTests: XCTestCase {}\n"),
    ("Badge.swift", "struct Badge: Titled, Loading {\n    var title: String {\n        get { \"\" }\n        set {}\n    }\n    func fetch() async {}\n}\n"),
    ("Office.swift", "class Printer {\n    func save(now: Bool) {\n        if now {}\n    }\n}\nclass Office {\n    var printer = Printer()\n}\n"),
    ("Run.swift", "final class LeafTests: BaseTests {}\nfunc run(office: Office) {\n    show(1, then: { })\n    office.printer.save(now: true)\n}\n"),
];
const SWIFT_FACT_RULES: [&str; 5] = ["async-without-await", "final-test-case", "flag-parameter-only-selects-branch", "trailing-closure", "unused-setter-value"];

/// One edit of one file of [`SWIFT_FACTS`], and the rules that report after it.
struct FactEdit {
    name: &'static str,
    file: &'static str,
    /// The part of the file that is replaced, and what replaces it.
    change: (&'static str, &'static str),
    reported: &'static [&'static str],
}

fn swift_fact_edits() -> [FactEdit; 6] {
    let edit = |name, file, change, reported| FactEdit { name, file, change, reported };
    [
        edit("a comment", "Run.swift", ("final class", "// Runs.\nfinal class"), &["flag-parameter-only-selects-branch"]),
        edit("a body", "Office.swift", ("if now {}", "if now {\n            _ = 1\n        }"), &["flag-parameter-only-selects-branch"]),
        edit("protocol requirements", "Asks.swift", ("{ get set }\n}\nprotocol Loading {\n    func fetch() async", "{ get }\n}\nprotocol Loading {\n    func fetch()"), &["async-without-await", "flag-parameter-only-selects-branch", "unused-setter-value"]),
        edit("a typealias", "Api.swift", ("() -> Void\nfunc", "String\nfunc"), &["flag-parameter-only-selects-branch", "trailing-closure"]),
        edit("a property type", "Office.swift", ("var printer = Printer()", "var printer = Office()"), &[]),
        edit("a supertype", "Run.swift", ("LeafTests: BaseTests", "LeafTests: XCTestCase"), &["final-test-case", "flag-parameter-only-selects-branch"]),
    ]
}

/// The rules of the findings, each once.
fn reporting(findings: &[String]) -> Vec<&'static str> {
    SWIFT_FACT_RULES.into_iter().filter(|rule| findings.iter().any(|finding| finding.contains(rule))).collect()
}

/// Every project check joins the summaries of the unchanged files with that of the edited one,
/// which alone is parsed, and reports what a cold run reports; the edit is then undone.
#[test]
fn swift_project_checks_parse_only_the_edited_file_and_agree_with_a_cold_run() {
    let warm = Project::new(&SWIFT_FACTS);
    for (file, configured) in &configuration("**/*.swift", &SWIFT_FACT_RULES.map(|rule| format!("swift.{rule}")).join("\", \"")) {
        warm.write(file, configured);
    }
    let base = warm.check().0;
    assert_eq!(reporting(&base), ["flag-parameter-only-selects-branch"], "{base:?}");
    for FactEdit { name, file, change: (from, to), reported } in swift_fact_edits() {
        let text = SWIFT_FACTS.iter().find(|(path, _)| *path == file).expect("file").1;
        assert!(text.contains(from), "{name}");
        warm.write(file, &text.replace(from, to));
        let (found, _, log) = warm.run();
        assert_eq!(found, warm.cold().check().0, "{name}: warm and cold differ");
        assert_eq!(reporting(&found), reported, "{name}: {found:?}");
        let parsed: Vec<&str> = log.lines().filter(|line| line.contains("event=project-summaries ")).collect();
        assert_eq!(parsed.len(), SWIFT_FACT_RULES.len(), "{name}: {log}");
        assert!(parsed.iter().all(|line| line.contains("files=5 parsed=1 cached=4")), "{name}: {parsed:?}");
        warm.write(file, text);
        let (undone, _, log) = warm.run();
        assert_eq!(undone, base, "{name} undone");
        assert!(log.lines().filter(|line| line.contains("event=project-summaries ")).all(|line| line.contains("parsed=0")), "{name} undone: {log}");
    }
}
