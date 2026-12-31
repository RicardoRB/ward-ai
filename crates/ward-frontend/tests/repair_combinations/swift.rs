//! Swift repairs no text: its recent and rare forms stand next to each other and to usual code.

use crate::support::Forms;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_frontend::infrastructure::swift::SwiftFrontend;

const RECENT: &[&str] = &[
    "#Preview {\n  Text(\"a\")\n}",
    "let url = #URL(\"https://example.org\")",
    "func typed() throws(Failure) { throw Failure() }",
    "func packs<each T>(_ value: repeat each T) -> (repeat each T) { (repeat each value) }",
    "struct File: ~Copyable { consuming func close() {} }",
    "func borrowed(_ a: borrowing File, b: consuming File) {}",
    "let level = if score > 1 { \"high\" } else { \"low\" }",
    "let kind = switch value { case 1: \"a\"\n  default: \"b\" }",
    "let pattern = /[0-9]+(a|b)/",
    "nonisolated struct Card { let id: Int }",
    "actor Store { nonisolated(unsafe) var shared = 1; isolated deinit {} }",
    "@MainActor final class Owner { @Published private(set) var name: String? }",
    "for try await var item in stream where item > 0 { item += 1 }",
    "func opaque(_ x: some P) -> any Q { x }",
    "if case let .some(x?) = y, #available(iOS 17, *) {}",
    "let raw = #\"a \\#(b) \"c\" \"#",
    "class Bridge { public @objc func run() {} }",
    "public @objc class Exported {}",
    "struct Pending { #warning(\"todo\") }",
    "switch block { case (let call as () -> Int)?: call()\n  default: break }",
    "struct Buffer<let count: Int> {}",
    "struct Wrapper { var x: Int { init(newValue) { y = newValue }\n  get { y } set { y = newValue } } }",
];

const USUAL: &[&str] = &[
    "func add(_ a: Int, to b: Int = 0) -> Int { a + b }",
    "struct Point: Equatable { var x = 0, y: Int; mutating func move() { x += 1 } }",
    "enum Result<T> { case ok(T), failed(Error)\n  indirect case nested(Result) }",
    "protocol Loading: AnyObject {\n  associatedtype Item\n  var item: Item { get set }\n}",
    "extension Array where Element == Int { var total: Int { reduce(0, +) } }",
    "class Node { weak var parent: Node?; deinit { print(\"each repeat macro\") } }",
    "func guarded(_ a: Int?) { guard let a else { return }; defer { print(a) }; while a > 0 { break } }",
    "let mapped = items.filter { $0 > 1 }.map { item -> String in \"\\(item)\" }",
    "do { try await load() } catch let error as Failure where error.retry { } catch { }",
    "let ratio = total / count / 2 // a /regex/ look-alike",
    "for (index, value) in values.enumerated() { switch value { case 0..<10: continue\n  default: break } }",
    "typealias Handler = @Sendable (Int) async throws -> Void",
];

/// The place of the first error without its message.
fn shape(text: &str) -> Result<SyntaxNode, (usize, usize)> {
    SwiftFrontend::tree(text).map_err(|(line, column, _)| (line, column))
}

const FORMS: Forms = Forms {
    repaired: RECENT,
    usual: USUAL,
    headers: &[],
    not_read: &[],
    other_tree: &[],
    not_read_together: &[],
    containers: &["top_level", "statements", "statements_impl"],
};

#[test]
fn a_swift_form_changes_nothing_of_another() {
    FORMS.assert_pairs(&shape);
}

#[test]
fn every_swift_form_together_reads_as_each_alone() {
    FORMS.assert_together(&shape);
}
