//! `ward:swift/redundant-public-accessibility` over small packages: what stays public though only
//! its own module spells it, and what is still reported.

mod common;

use common::{engine, rules};
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_lang_swift::application::checks::swift_providers;
use ward_lang_swift::domain::dependency::SwiftModuleResolver;
use ward_lang_swift::domain::layout::{MANIFEST, layout_of};
use ward_lang_swift::domain::summary::SwiftFileSummarizer;
use ward_lang_swift::infrastructure::fragment::parse_fragment;

const RULE: &str = "ward:swift/redundant-public-accessibility";
const TARGETS: &str = r#"targets: [.target(name: "Kit"), .executableTarget(name: "App", dependencies: ["Kit"])]"#;

/// The names reported in the package of `products` whose module `Kit` holds `kit` and a second
/// file that spells `spelled`, while the other module holds `app`.
fn reported(products: &str, kit: &str, spelled: &str, app: &str) -> Vec<String> {
    let manifest = format!("let package = Package(name: \"P\", products: [{products}], {TARGETS})");
    let files = [
        (MANIFEST, manifest.clone()),
        ("Sources/Kit/Kit.swift", kit.to_owned()),
        ("Sources/Kit/Use.swift", format!("func use() {{\n{spelled}\n}}\n")),
        ("Sources/App/main.swift", app.to_owned()),
    ];
    let units: Vec<SourceUnit> = files.iter().map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Swift, text.as_str()).expect("unit")).collect();
    let support = DependencySupport {
        language: AnalysisLanguage::Swift,
        summarizer: Arc::new(SwiftFileSummarizer),
        resolver: Arc::new(SwiftModuleResolver::new(layout_of(&BTreeMap::from([(MANIFEST.to_owned(), manifest)])))),
    };
    let (runner, frontends) = engine(CheckRegistry::new(swift_providers(parse_fragment)).expect("registry"));
    let chosen: Vec<_> = rules().into_iter().filter(|rule| rule.id() == RULE).collect();
    let mut names: Vec<String> = runner
        .run_symbols(&units, &frontends, &[support], &chosen, &BTreeMap::new())
        .iter()
        .filter_map(|finding| finding.message().split('\'').nth(1).map(str::to_owned))
        .collect();
    names.sort();
    names
}

fn internal(kit: &str, spelled: &str) -> Vec<String> {
    reported("", kit, spelled, "")
}

#[test]
fn a_public_declaration_that_only_its_module_spells_is_reported() {
    let kit = "public struct Box { public var size = 0 }\npublic func pack() {}\n";
    assert_eq!(internal(kit, "_ = Box().size\npack()"), ["Box", "pack", "size"]);
}

#[test]
fn a_library_product_keeps_the_public_interface_of_its_targets() {
    let kit = "public struct Box {}\n";
    let library = r#".library(name: "Kit", targets: ["Kit"])"#;
    assert!(reported(library, kit, "_ = Box()", "").is_empty());
    assert!(reported(r#".library(name: "Kit", targets: names)"#, kit, "_ = Box()", "").is_empty());
    assert_eq!(reported(r#".library(name: "Other", targets: ["App"])"#, kit, "_ = Box()", ""), ["Box"]);
}

#[test]
fn a_type_that_the_interface_of_a_used_declaration_writes_stays_public() {
    let kit = "public struct Parameter {}\npublic struct Result {}\npublic struct Stored {}\npublic struct Inferred {}\n\
        public struct Constraint {}\npublic class Base {}\npublic struct Aliased {}\npublic struct Case {}\n\
        public enum Choice { case one(Case) }\npublic typealias Alias = Aliased\n\
        public struct Outer { public var stored: Stored; public var inferred = Inferred() }\n\
        public class Derived: Base {}\n\
        public func take<T: Constraint>(_ value: Parameter, _ t: T) -> Result { fatalError() }\n";
    let spelled = "_ = [Parameter.self, Result.self, Stored.self, Inferred.self, Constraint.self, Base.self, Aliased.self, Case.self]";
    let app = "import Kit\n_ = (Choice.self, Alias.self, Outer.self, Derived.self)\ntake(1, 2)\n";
    assert!(reported("", kit, spelled, app).is_empty());
}

#[test]
fn a_type_that_only_an_internal_interface_writes_is_reported() {
    let kit = "public struct Parameter {}\npublic func take(_ value: Parameter) {}\n\
        public struct Hidden {}\nstruct Internal { public var hidden: Hidden }\n";
    // `take` becomes internal too, so nothing keeps `Parameter`
    assert_eq!(internal(kit, "take(Parameter())\n_ = Internal(hidden: Hidden())"), ["Hidden", "Parameter", "hidden", "take"]);
}

#[test]
fn a_witness_of_a_public_or_unknown_protocol_and_an_override_stay_public() {
    let kit = "public protocol Shape { func area() }\n\
        public struct Square: Shape { public func area() {}\n public func side() {} }\n\
        public struct Text: CustomStringConvertible, @unchecked Sendable { public var description: String { \"\" }\n public func trim() {} }\n\
        public struct Screen: View { public var title = 0 }\n\
        public class Base { public func run() {} }\n\
        public class Derived: Base { public override func run() {} }\n";
    let spelled = "let s = Square()\ns.area()\ns.side()\n_ = Text().description\nText().trim()\n_ = Screen().title\nDerived().run()";
    let app = "import Kit\nlet shape: Shape\n_ = (Square.self, Text.self, Screen.self, Base.self, Derived.self)\n";
    // the base `run` can be internal; its public override cannot be reported before it is
    assert_eq!(reported("", kit, spelled, app), ["run", "side", "trim"]);
}

#[test]
fn a_type_that_an_extension_of_a_protocol_serves_to_another_module_stays_public() {
    let kit = "public protocol Named {}\npublic extension Named { var greeting: String { \"\" } }\n";
    assert!(reported("", kit, "let x: Named", "import Kit\n_ = value.greeting\n").is_empty());
}

#[test]
fn what_inlinable_code_default_values_and_the_runtime_use_stays_public() {
    let kit = "public func helper() {}\n@inlinable public func outer() { helper() }\n\
        public func fallback() -> Int { 0 }\npublic func shown(_ n: Int = fallback()) {}\n\
        public class Bridge { @objc public func tap() {} }\n\
        @propertyWrapper public struct Clamped { public var wrappedValue: Int }\n\
        public struct Model { @Clamped public var level: Int }\n";
    let spelled = "helper()\n_ = fallback()\nBridge().tap()\n_ = Clamped(wrappedValue: 1).wrappedValue";
    let app = "import Kit\nouter()\nshown()\n_ = (Bridge.self, Model.self)\n";
    assert!(reported("", kit, spelled, app).is_empty());
}

#[test]
fn members_that_owe_nothing_to_a_type_from_outside_or_an_internal_protocol_are_reported() {
    let kit = "extension String { public func trimmedTwice() {} }\n\
        protocol Loading { func load() }\n\
        public struct Loader: Loading { public func load() {} }\n";
    let spelled = "\"\".trimmedTwice()\nLoader().load()";
    let app = "import Kit\n_ = Loader.self\n";
    assert_eq!(reported("", kit, spelled, app), ["load", "trimmedTwice"]);
}

#[test]
fn a_witness_of_a_common_protocol_stays_public_and_its_other_members_are_reported() {
    let kit = "public struct Card: View { public var body: Int { 0 }\n public func flip() {} }\n\
        public struct Dim: ViewModifier { public func body(content: Content) -> Int { 0 }\n public func dim() {} }\n\
        public class Store: ObservableObject { public var objectWillChange = 0\n public func save() {} }\n\
        public enum Kind: CaseIterable { case one\n public static var allCases: [Kind] { [] }\n public func label() {} }\n\
        public struct Code: RawRepresentable { public var rawValue: Int\n public init(rawValue: Int) { self.rawValue = rawValue }\n public func hex() {} }\n\
        public struct Failure: LocalizedError { public var errorDescription: String? { nil }\n public func retry() {} }\n";
    let spelled = "_ = (Card().body, Dim().body, Store().objectWillChange, Kind.allCases, Code(rawValue: 1).rawValue, Failure().errorDescription)\n\
        Card().flip(); Dim().dim(); Store().save(); Kind.one.label(); Code(rawValue: 1).hex(); Failure().retry()";
    let app = "import Kit\n_ = (Card.self, Dim.self, Store.self, Kind.self, Code.self, Failure.self)\n";
    assert_eq!(reported("", kit, spelled, app), ["dim", "flip", "hex", "label", "retry", "save"]);
}

#[test]
fn builders_of_parameters_and_generic_arguments_of_a_superclass_stay_public() {
    let kit = "@resultBuilder public struct Rows { public static func buildBlock() -> Int { 0 } }\n\
        public struct Table { public init(@Rows content: () -> Int) {} }\n\
        public struct Root {}\npublic class Host: UIHostingController<Root> {}\n";
    let spelled = "_ = (Rows.self, Root.self, Rows.buildBlock())";
    let app = "import Kit\n_ = (Table.self, Host.self)\n";
    assert!(reported("", kit, spelled, app).is_empty());
}

#[test]
fn a_public_protocol_without_requirements_that_another_module_uses_stays_public() {
    let kit = "public protocol Marked {}\nextension Marked { public func mark() {} }\nextension Int: Marked {}\n";
    assert!(reported("", kit, "let x: Marked? = nil", "import Kit\n1.mark()\n").is_empty());
}
