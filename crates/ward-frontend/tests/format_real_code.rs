//! Shapes of real code that a formatter once refused, because its output lost or moved a token or
//! did not format to itself, and code its parser once rejected. Each source formats to the text
//! beside it.

use std::collections::BTreeMap;
use ward_analysis_api::domain::format::{FormatOptions, FormatResult, FormatSyntax, SourceFormatter};
use ward_analysis_engine::domain::format::FormatSafety;
use ward_frontend::infrastructure::format::csharp::{CSharpFormatSyntax, CSharpFormatter};
use ward_frontend::infrastructure::format::ecma::{TypeScriptFormatSyntax, TypeScriptFormatter};
use ward_frontend::infrastructure::format::python::{PythonFormatSyntax, PythonFormatter};
use ward_frontend::infrastructure::format::rust::{RustFormatSyntax, RustFormatter};
use ward_frontend::infrastructure::format::swift::{SwiftFormatSyntax, SwiftFormatter};

fn assert_formats(formatter: &dyn SourceFormatter, syntax: &dyn FormatSyntax, source: &str, expected: &str) {
    let options = FormatOptions::new(BTreeMap::new());
    let expected = if source == expected {
        FormatResult::Unchanged
    } else {
        FormatResult::Formatted(expected.to_owned())
    };
    assert_eq!(FormatSafety::new(syntax).format_safely(formatter, &options, source), expected);
}

fn assert_kept(formatter: &dyn SourceFormatter, syntax: &dyn FormatSyntax, source: &str) {
    assert_formats(formatter, syntax, source, source);
}

#[test]
fn a_brace_in_the_text_of_a_template_opens_nothing() {
    let source = "const diagram = `class A {\n  b }} ${name}} {`;\nconst after = () => {\n  run();\n};\n";
    assert_kept(&TypeScriptFormatter, &TypeScriptFormatSyntax, source);
}

#[test]
fn the_sign_of_an_optional_mark_touches_it() {
    let source = "type A<T> = { -readonly [P in keyof T]-?: T[P]; } & { [P in keyof T]+?: T[P] };\n";
    assert_kept(&TypeScriptFormatter, &TypeScriptFormatSyntax, source);
}

#[test]
fn a_return_type_after_a_trailing_comma_is_laid_out_once() {
    let source = "const f = (\n  pair: number[],\n): { x: number; y: number } => pair;\n";
    let expected = "const f = (pair: number[]): {\n  x: number;\n  y: number\n} => pair;\n";
    assert_formats(&TypeScriptFormatter, &TypeScriptFormatSyntax, source, expected);
}

#[test]
fn a_python_emoji_does_not_turn_a_hash_or_a_backslash_in_a_string_into_code() {
    let source = "print(\"📭 none\")\nif line.startswith(\"#\"):  # 📭 kept\n    ref = f\"{line.lstrip('#')}\"\ntext = line + \\\n    \"a\\t\"\nstart(\"b\\n\", text)\n";
    assert_kept(&PythonFormatter, &PythonFormatSyntax, source);
}

#[test]
fn a_float_that_ends_with_a_dot_keeps_its_space_before_a_range() {
    let source = "fn main() {\n    let a = (0. ..=1.).contains(&x) && (0. ..h).contains(&x);\n    match x {\n        3.. => 1,\n        _ => 2,\n    }\n}\n";
    assert_kept(&RustFormatter, &RustFormatSyntax, source);
}

#[test]
fn a_swift_postfix_range_keeps_the_space_after_it() {
    let source = "func f() {\n    for i in 0... { print(i) }\n    for i in 0... where i > 2 { print(i) }\n    let tail = values[1...]\n}\n";
    assert_kept(&SwiftFormatter, &SwiftFormatSyntax, source);
}

#[test]
fn swift_isolation_arguments_and_an_extension_of_an_optional_parse() {
    let source = "extension Text? {\n    nonisolated(nonsending) static func a() async {}\n    public nonisolated(nonsending) func b(run: sending @isolated(any) (Int?) -> Void) async {}\n}\n\nfunc run(_ body: nonisolated(nonsending) () async -> Void) {}\n";
    assert_kept(&SwiftFormatter, &SwiftFormatSyntax, source);
}

#[test]
fn a_c_sharp_null_test_before_a_null_conditional_access_keeps_its_tokens() {
    let source = "class C\n{\n    bool A(C w) => w is null || w?.Asks == true;\n    bool B(C w) => w is not null && w?.Asks()?.Done;\n}\n";
    assert_kept(&CSharpFormatter, &CSharpFormatSyntax, source);
}

#[test]
fn a_c_sharp_deconstruction_keeps_its_types_and_its_var() {
    let source = "class C\n{\n    void A(object fields)\n    {\n        foreach ((string name, bool value) in fields) { }\n        foreach ((var name, (int a, _)) in fields) { }\n    }\n    int B(object v) => v switch\n    {\n        var (a, (b, _)) => 1,\n        var _ => 2,\n    };\n}\n";
    assert_kept(&CSharpFormatter, &CSharpFormatSyntax, source);
}

#[test]
fn a_hash_in_a_c_sharp_interpolation_format_is_no_directive() {
    let source = "class C\n{\n    string A(double x) => $\"{x / 2:0.#} KB {global::System.Math.Abs(x):#,##0}\";\n    int B;\n}\n";
    assert_kept(&CSharpFormatter, &CSharpFormatSyntax, source);
}
