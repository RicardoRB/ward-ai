//! Shapes of real code that a formatter once refused, because its output lost or moved a token or
//! did not format to itself, and code its parser once rejected. Each source formats to the text
//! beside it.

use std::collections::BTreeMap;
use ward_analysis_api::domain::format::{FormatOptions, FormatResult, FormatSyntax, SourceFormatter};
use ward_analysis_engine::domain::format::FormatSafety;
use ward_frontend_node::infrastructure::format::ecma::{TypeScriptFormatSyntax, TypeScriptFormatter};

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
