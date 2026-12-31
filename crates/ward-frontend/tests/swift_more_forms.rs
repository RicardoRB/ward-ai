//! Valid Swift the parser rejected (#1415): each form parses, keeps its tokens through the formatter
//! and formats to itself a second time, and a wrong variant of it is still a syntax error.

mod recent_syntax;

use recent_syntax::{Language, check, findings};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SyntaxNode};
use ward_frontend::infrastructure::format::swift::{SwiftFormatSyntax, SwiftFormatter};
use ward_frontend::infrastructure::swift::SwiftFrontend;

const SWIFT: Language = Language {
    language: AnalysisLanguage::Swift,
    path: "m.swift",
    frontend: &SwiftFrontend,
    formatter: &SwiftFormatter,
    syntax: &SwiftFormatSyntax,
};

/// Each wrong source has a syntax finding.
fn rejected(sources: &[&str]) {
    for source in sources {
        assert!(findings(&SWIFT, source) > 0, "no syntax finding in:\n{source}");
    }
}

#[test]
fn an_attribute_may_follow_a_modifier() {
    check(
        &SWIFT,
        &[
            "class A {\n  public @objc func f() {}\n}\n",
            "class A {\n  private @objc dynamic var x = 0\n  override @MainActor init() {}\n}\n",
            "public @frozen enum E {\n  case a\n}\n",
            "public @objc class A {}\nfinal @MainActor class B {}\ninternal @frozen struct C {}\n",
            "public @objc protocol P {}\npublic @MainActor extension A {}\n",
            "class A {\n  final @available(*, deprecated) class func f() {}\n}\n",
        ],
    );
    rejected(&["class A {\n  public @ func f() {}\n}\n", "class A {\n  public @objc\n}\n"]);
}

#[test]
fn a_type_body_may_hold_a_diagnostic_macro() {
    check(
        &SWIFT,
        &[
            "struct A {\n  #warning(\"todo\")\n  #error(\"no\")\n  var x: Int\n}\n",
            "class A {\n  #warning(\"todo\")\n}\n",
            "enum E {\n  case a\n  #warning(\"todo\")\n}\n",
            "enum E: Int {\n  case a = 1\n  #warning(\"todo\")\n}\n",
            "protocol P {\n  #warning(\"todo\")\n}\n",
            "extension A {\n  #warning(\"todo\")\n}\n",
        ],
    );
    rejected(&["struct A {\n  #(\"todo\")\n}\n", "struct A {\n  #warning(\"todo\"\n}\n"]);
}

#[test]
fn enum_members_may_be_separated_by_semicolons() {
    check(
        &SWIFT,
        &[
            "enum S { static let a = 1; static let b = 2 }\n",
            "enum S {\n  static let a = 1;\n  static let b = 2;\n}\n",
            "enum S { case a; case b; func f() {}; var c: Int { 0 } }\n",
            "enum S: Int { case a = 1; case b; static let c = 2; }\n",
            "enum S: Int {\n  case a = 1;\n  func f() {};\n}\n",
            "extension S { static let a = 1; static let b = 2 }\n",
            "protocol P { var a: Int { get }; func f() }\n",
        ],
    );
    rejected(&["enum S { ; case a }\n", "enum S { case a;; }\n"]);
}

#[test]
fn a_case_may_match_an_optional_typed_binding() {
    check(&SWIFT, &["switch a {\ncase (let f as () -> Int)?: f()\ndefault: break\n}\n"]);
    rejected(&["switch a {\ncase (let f as () -> Int?: f()\ndefault: break\n}\n"]);
}

#[test]
fn a_generic_parameter_may_be_a_value() {
    check(
        &SWIFT,
        &[
            "struct Buffer<let count: Int> {}\n",
            "struct Grid<Element, let rows: Int, let columns: Int> {}\n",
            "func f<let n: Int>(_ b: Buffer<n>) {}\n",
        ],
    );
    rejected(&["struct Buffer<let count> {}\n", "struct Buffer<let: Int> {}\n"]);
}

#[test]
fn a_property_may_have_an_init_accessor() {
    check(
        &SWIFT,
        &[
            "struct A {\n  var x: Int {\n    @storageRestrictions(initializes: y)\n    init(newValue) {\n      y = newValue\n    }\n    get {\n      y\n    }\n    set {\n      y = newValue\n    }\n  }\n}\n",
            "struct A {\n  var x: Int {\n    get {\n      y\n    }\n    init {\n      y = newValue\n    }\n  }\n}\n",
        ],
    );
    rejected(&["struct A {\n  var x: Int {\n    init(1) {}\n    get { y }\n  }\n}\n"]);
}

/// The line and column of every node, in order.
fn places(node: &SyntaxNode, found: &mut Vec<(String, usize, usize)>) {
    found.push((node.kind.as_str().to_owned(), node.span.start_line(), node.span.start_column()));
    node.children.iter().for_each(|child| places(child, found));
}

#[test]
fn a_byte_order_mark_moves_no_line_or_column() {
    let plain = "import Foundation\nfunc f() {}\n";
    let marked = format!("\u{feff}{plain}");
    check(&SWIFT, &[&marked]);
    let of = |text: &str| {
        let mut found = Vec::new();
        places(&SwiftFrontend::tree(text).expect("parses"), &mut found);
        found
    };
    assert_eq!(of(&marked), of(plain));
    // a mark anywhere else is no space
    rejected(&["let a = 1\n\u{feff}\u{feff}let = \n"]);
}
