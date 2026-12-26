//! Valid Swift the parser rejected (#1378): each source parses, formats
//! without a change of its tokens and formats to itself a second time.

mod recent_syntax;

use recent_syntax::{Language, check, findings};
use std::collections::BTreeMap;
use ward_analysis_api::domain::format::{FormatOptions, FormatResult};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::FormatSafety;
use ward_frontend::infrastructure::format::swift::{SwiftFormatSyntax, SwiftFormatter};
use ward_frontend::infrastructure::swift::SwiftFrontend;

const SWIFT: Language = Language {
    language: AnalysisLanguage::Swift,
    path: "m.swift",
    frontend: &SwiftFrontend,
    formatter: &SwiftFormatter,
    syntax: &SwiftFormatSyntax,
};

#[test]
fn swift_type_declarations_may_be_nonisolated() {
    check(
        &SWIFT,
        &[
            "nonisolated struct Card {\n  let id: Int\n}\n",
            "public nonisolated enum Kind {\n  case one\n}\n",
            "nonisolated protocol Loading {\n  func load()\n}\n",
            "nonisolated class A {}\n",
            "public nonisolated final class A {}\n",
            "final nonisolated public class A {}\n",
            "nonisolated indirect enum E {\n  case a(E)\n}\n",
            "indirect nonisolated enum E {\n  case a(E)\n}\n",
            "nonisolated\nstruct A {}\n",
            "struct O {\n  nonisolated\n  protocol P {}\n  nonisolated\n  func f() {}\n}\n",
            "final nonisolated class A {}\n",
            "nonisolated public actor A {}\n",
            "nonisolated extension A {}\n",
            "nonisolated typealias Id = Int\n",
            "nonisolated func f() {}\n",
            "nonisolated(unsafe) var shared = 1\n",
            "@MainActor final class Owner {\n  isolated deinit {\n    print(1)\n  }\n}\n",
            "func f(isolated x: Int) {\n  let nonisolated = 1\n  let isolated = nonisolated\n  isolated(x)\n}\n",
        ],
    );
}

#[test]
fn swift_statements_and_expressions() {
    check(
        &SWIFT,
        &[
            "for var item in items {\n  item += 1\n}\n",
            "for var (a, b) in pairs {\n  a += b\n}\n",
            "for try await var item in stream where item > 0 {\n  item += 1\n}\n",
            "while await !ready() {}\n",
            "if !await ready() {}\n",
            "!await ready()\n",
            "let a = ok && !await ready()\n",
            "if await !ready() {}\n",
            "guard ready, await !store.contains(id) else {\n  return\n}\n",
            "let gone = try await !store.contains(id)\n",
            "total += try make()\n",
            "total += try await make()\n",
            "total = try await make()\n",
        ],
    );
}

#[test]
fn swift_attributes_types_and_the_interpreter_line() {
    check(
        &SWIFT,
        &[
            "struct Editor {\n  @FocusState<Int?>.Binding var focus: Int?\n}\n",
            "struct Editor {\n  @A.B<Int>.C<String>(1) var x: Int\n}\n",
            "let handler = unsafeBitCast(raw, to: (@Sendable (Int) -> Void).self)\n",
            "let type = (@convention(c) () -> Void).self\n",
            "#!/usr/bin/env swift\n\nprint(\"hi\")\n",
            "#!/usr/bin/swift -O\nimport Foundation\n",
        ],
    );
}

/// The layout of these sources is already Ward's, so the formatter must not touch them: a space
/// added or removed here would change what the text means or break it.
#[test]
fn swift_spacing_of_the_new_forms_is_kept() {
    let safety = FormatSafety::new(&SwiftFormatSyntax);
    let options = FormatOptions::new(BTreeMap::new());
    for source in [
        "while await !ready() {}\n",
        "while !await ready() {}\n",
        "let a = await -x\n",
        "let a = await ~x\n",
        "let a = try await !x\n",
        "let a = try !x\n",
        "@FocusState<Int?>.Binding var focus: Int?\n",
        "let t = (@Sendable(Int) -> Void).self\n",
        "let t = (@MainActor @Sendable() -> Void)?.self\n",
        "#!/usr/bin/env swift   \nprint(1)\n",
    ] {
        let result = safety.format_safely(&SwiftFormatter, &options, source);
        assert_eq!(result, FormatResult::Unchanged, "{source}");
    }
}

#[test]
fn swift_forms_near_the_new_ones_stay_rejected() {
    for source in [
        "isolated struct A {}\n",
        "nonisolated public nonisolated struct A {}\n",
        "for var in items {}\n",
        "total += try\n",
        "let x = await !\n",
        " #!/usr/bin/env swift\n",
        "print(1)\n#!/usr/bin/env swift\n",
    ] {
        assert_eq!(findings(&SWIFT, source), 1, "{source}");
    }
    assert_eq!(findings(&SWIFT, "\u{feff}#!/usr/bin/env swift\nprint(1)\n"), 0);
}
