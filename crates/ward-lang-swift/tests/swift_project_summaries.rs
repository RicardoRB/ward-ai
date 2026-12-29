//! The project checks of the Swift rules read the facts of each file that the engine keeps: no
//! bundled rule asks for trees, the facts read back from their text, and joining the texts gives
//! what joining the trees gives.

use serde::de::DeserializeOwned;
use std::collections::BTreeMap;
use std::fmt::Debug;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{CheckRegistry, DeclarativeRuleMatcher, RuleFile};
use ward_analysis_engine::domain::check::{FileSummaries, ProjectCheck};
use ward_analysis_engine::domain::rule::{CompiledRule, RuleMatcher};
use ward_frontend::infrastructure::swift::SwiftFrontend;
use ward_lang_swift::application::SWIFT_RULE_FILES;
use ward_lang_swift::application::checks::swift_providers;
use ward_lang_swift::domain::checks::asynchrony::AsyncWithoutAwait;
use ward_lang_swift::domain::checks::flag_callers::FlagParameterCheck;
use ward_lang_swift::domain::checks::over_facts::{FactsCheck, OverFacts, decode};
use ward_lang_swift::domain::checks::setter_requirements::UnusedSetterValue;
use ward_lang_swift::domain::checks::trailing_closures::TrailingClosure;
use ward_lang_swift::domain::checks::types::FinalTestCase;
use ward_lang_swift::infrastructure::fragment::parse_fragment;

fn project_rules() -> Vec<Box<dyn CompiledRule>> {
    let matcher = DeclarativeRuleMatcher::new(CheckRegistry::new(swift_providers(parse_fragment)).expect("registry"));
    // a rule whose check needs another provider, such as a taint rule, is no project rule
    let rules = SWIFT_RULE_FILES.iter().flat_map(|(name, text)| RuleFile::read(name, text).expect("valid rule file"));
    rules.filter_map(|rule| matcher.compile(&rule).ok()).filter(|rule| rule.is_project()).collect()
}

#[test]
fn no_bundled_project_rule_asks_for_the_trees() {
    let rules = project_rules();
    for rule in &rules {
        assert!(rule.summaries().is_some(), "{} asks for the trees of the project", rule.definition().id());
    }
    assert!(rules.len() >= 5, "{} project rules", rules.len());
}

fn tree(path: &str, text: &str) -> SyntaxNode {
    let unit = SourceUnit::new(path, AnalysisLanguage::Swift, text).expect("unit");
    let parsed = SwiftFrontend.parse(&unit);
    assert!(parsed.diagnostics.is_empty(), "{path}: {:?}", parsed.diagnostics);
    parsed.tree
}

/// Checks the facts of every file and the join of their texts, and returns the `file:line` of each
/// finding.
fn joined<C>(check: C, files: &[(&str, &str)]) -> Vec<String>
where
    C: FactsCheck,
    C::Facts: DeserializeOwned + PartialEq + Debug,
{
    let check = OverFacts(check);
    let trees: BTreeMap<String, SyntaxNode> = files.iter().map(|(path, text)| ((*path).to_owned(), tree(path, text))).collect();
    let mut summaries = BTreeMap::new();
    for (path, tree) in &trees {
        let text = check.summarize(tree);
        assert_eq!(decode::<C::Facts>(&text), Some(check.0.read(tree)), "{path}: {text}");
        assert!(check.is_readable(&text));
        assert!(!check.is_readable(&text.replacen("[1,", "[2,", 1)), "another format is read");
        assert!(!check.is_readable(&text[..text.len() - 1]), "a cut text is read");
        summaries.insert(path.clone(), text);
    }
    let found = check.join(&summaries);
    assert_eq!(found, check.project(&trees));
    found.iter().map(|m| format!("{}:{}", m.path, m.span.map_or(0, |span| span.start_line()))).collect()
}

fn message() -> String {
    "{value}".to_owned()
}

#[test]
fn a_test_case_that_another_file_inherits_is_left_alone() {
    let base = "class BaseTests: XCTestCase {}\nclass LeafTests: XCTestCase {}\nfinal class Done: XCTestCase {}\n";
    let user = "final class More: BaseTests {}\n";
    assert_eq!(joined(FinalTestCase { message: message() }, &[("A.swift", base), ("B.swift", user)]), ["A.swift:2"]);
}

#[test]
fn a_trailing_closure_reads_the_parameters_of_other_files() {
    let api = "typealias Handler = () -> Void\ntypealias Name = [String]\nstruct Box {\n    init(_ a: Int, extra: Handler? = nil, then: () -> Void) {}\n}\nfunc load(_ a: Int, names: Name = [], then: () -> Void) {}\nfunc show(_ a: Int, style: Handler? = nil, then: () -> Void) {}\n";
    let calls = "func run() {\n    load(1, then: { })\n    show(1, then: { })\n    Box(1, then: { })\n    unknown(1, then: { })\n    unknown({ })\n    value.map(transform).filter({ $0 })\n}\n";
    let found = joined(TrailingClosure { message: message() }, &[("Api.swift", api), ("Calls.swift", calls)]);
    assert_eq!(found, ["Calls.swift:2", "Calls.swift:6", "Calls.swift:7"]);
}

#[test]
fn an_empty_setter_reads_the_requirements_of_other_files() {
    let asks = "protocol Titled {\n    var title: String { get set }\n}\nprotocol Captioned: Titled {}\n";
    let badge = "struct Badge: Captioned {\n    var title: String {\n        get { \"\" }\n        set {}\n    }\n    var note: String {\n        get { \"\" }\n        set {}\n    }\n}\n";
    let extension = "extension Plain where Self: Titled {\n    var title: String {\n        get { \"\" }\n        set {}\n    }\n}\n";
    let files = [("A.swift", asks), ("B.swift", badge), ("C.swift", extension)];
    assert_eq!(joined(UnusedSetterValue { message: message() }, &files), ["B.swift:8"]);
}

#[test]
fn an_async_function_reads_requirements_and_uses_of_other_files() {
    let jobs = "struct Jobs: Loading {\n    var title = \"\"\n    static func load() async {}\n    func fetch() async {}\n    func store(to: Int) async {}\n    func title() async {}\n    func idle() async {}\n}\nfunc save() async {}\nfunc hidden() async {}\n";
    let user = "protocol Loading {\n    func fetch() async\n}\nfunc start(value: Other) {\n    run(Jobs.load)\n    run(value.store(to:))\n    run(value.title)\n    let handler = save\n}\nlet hidden = 1\n";
    let later = "func late() {\n    run(hidden)\n}\n";
    let files = [("A.swift", jobs), ("B.swift", user), ("C.swift", later)];
    let found = joined(AsyncWithoutAwait { message: message() }, &files);
    assert_eq!(found, ["A.swift:6", "A.swift:7", "A.swift:10"]);
}

#[test]
fn a_flag_parameter_reads_the_types_of_other_files() {
    let printer = "class Printer {\n    static let shared = Printer()\n    func print(_ loud: Bool) {\n        if loud {}\n    }\n    func save(now: Bool) {\n        if now {}\n    }\n    func draw(wide: Bool) {\n        if wide {}\n    }\n    static func make() -> Printer { Printer() }\n}\n";
    let owner = "class Office {\n    var printers: [Printer] = []\n    let maker = { Printer.make() }\n    var spare = Printer.shared\n}\n";
    let calls = "extension Office {\n    func run() {\n        printers.forEach { $0.print(true) }\n        maker().save(now: false)\n        let draw = spare.draw\n        draw(true)\n    }\n}\n";
    let files = [("A.swift", printer), ("B.swift", owner), ("C.swift", calls)];
    assert_eq!(joined(FlagParameterCheck::new(message()), &files), ["A.swift:3", "A.swift:6", "A.swift:9"]);
}
