//! Every TypeScript and JavaScript format fixture of `ward-frontend-antlr` passes the checks of the
//! Java `FormatFixtureChecks` with the default options, as `TypeScriptFormatterFixturesTest` and
//! `JavaScriptFormatterFixturesTest` run them, and a second run changes nothing. The assertions of
//! `EcmaFormatSafetyTest`, `EcmaFormatSyntaxTest` and `EcmaIndentStyleTest` follow.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::format::{
    FormatOption, FormatOptions, FormatResult, FormatSyntax, SourceFormatter,
};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::format::FormatSafety;
use ward_frontend::infrastructure::format::ecma::{
    JavaScriptFormatSyntax, JavaScriptFormatter, TypeScriptFormatSyntax, TypeScriptFormatter,
};

const COMMENT: &str = "comment";

fn fixtures(language: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ward-frontend-antlr/src/test/resources/format")
        .join(language)
}

fn cases(language: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(fixtures(language))
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// The checks of the Java `FormatFixtureChecks` for one formatter.
struct Checks<'a> {
    formatter: &'a dyn SourceFormatter,
    safety: FormatSafety<'a>,
    options: FormatOptions,
}

impl Checks<'_> {
    fn problems(&self, input: &str, expected: Option<&str>) -> Vec<String> {
        let mut problems = Vec::new();
        let Some(golden) = expected else {
            if !matches!(self.run(input), FormatResult::Refused { .. }) {
                problems.push("expected the input to be refused".to_owned());
            }
            return problems;
        };
        if golden == input && self.run(input) != FormatResult::Unchanged {
            problems.push("formatted input must be unchanged".to_owned());
        }
        let outcome = self.outcome(input);
        if outcome != golden {
            problems.push(format!("golden output differs:\n{outcome}"));
        }
        if self.outcome(golden) != golden {
            problems.push("golden output is not stable".to_owned());
        }
        if self.comments(input) != self.comments(golden) {
            problems.push("comments changed".to_owned());
        }
        problems
    }

    fn run(&self, source: &str) -> FormatResult {
        self.safety
            .format_safely(self.formatter, &self.options, source)
    }

    fn outcome(&self, source: &str) -> String {
        match self.run(source) {
            FormatResult::Formatted(text) => text,
            FormatResult::Refused { reason, line } => format!("refused at line {line}: {reason}"),
            FormatResult::Unchanged => source.to_owned(),
        }
    }

    fn comments(&self, source: &str) -> Vec<String> {
        self.safety
            .parse(source)
            .tokens
            .into_iter()
            .filter(|token| token.token_type == COMMENT)
            .map(|token| token.text)
            .collect()
    }
}

fn run_fixtures(
    language: &str,
    extension: &str,
    formatter: &dyn SourceFormatter,
    syntax: &dyn FormatSyntax,
) -> usize {
    let checks = Checks {
        formatter,
        safety: FormatSafety::new(syntax),
        options: FormatOptions::defaults(&formatter.options()),
    };
    let mut failures = Vec::new();
    let names = cases(language);
    for name in &names {
        let dir = fixtures(language).join(name);
        let input = fs::read_to_string(dir.join(format!("input.{extension}"))).unwrap();
        let expected = fs::read_to_string(dir.join(format!("expected.{extension}"))).ok();
        let problems = checks.problems(&input, expected.as_deref());
        if !problems.is_empty() {
            failures.push(format!("{language}/{name}: {}", problems.join("; ")));
        }
        if let FormatResult::Formatted(text) = checks.run(&input) {
            assert_eq!(
                checks.run(&text),
                FormatResult::Unchanged,
                "{language}/{name} again"
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    names.len()
}

#[test]
fn every_typescript_fixture_formats_as_its_golden() {
    let cases = run_fixtures(
        "typescript",
        "ts",
        &TypeScriptFormatter,
        &TypeScriptFormatSyntax,
    );
    assert_eq!(cases, 16);
}

#[test]
fn every_javascript_fixture_formats_as_its_golden() {
    let cases = run_fixtures(
        "javascript",
        "js",
        &JavaScriptFormatter,
        &JavaScriptFormatSyntax,
    );
    assert_eq!(cases, 15);
}

const RETURN_SOURCE: &str = "function f() {\n  return 1;\n}\n";
const BROKEN_RETURN: &str = "function f() {\n  return\n  1;\n}\n";

/// A formatter that writes one fixed text, whatever the source.
struct FixedFormatter<'a> {
    delegate: &'a dyn SourceFormatter,
    output: &'static str,
}

impl SourceFormatter for FixedFormatter<'_> {
    fn language(&self) -> AnalysisLanguage {
        self.delegate.language()
    }

    fn options(&self) -> Vec<FormatOption> {
        self.delegate.options()
    }

    fn format(&self, _: &str, _: &FormatOptions) -> FormatResult {
        FormatResult::Formatted(self.output.to_owned())
    }
}

fn assert_refuses_break(syntax: &dyn FormatSyntax, formatter: &dyn SourceFormatter) {
    let broken = FixedFormatter {
        delegate: formatter,
        output: BROKEN_RETURN,
    };
    let options = FormatOptions::defaults(&formatter.options());
    let result = FormatSafety::new(syntax).format_safely(&broken, &options, RETURN_SOURCE);
    assert!(
        matches!(&result, FormatResult::Refused { reason, .. } if reason == "formatting changed the syntax tree"),
        "{result:?}"
    );
}

#[test]
fn type_script_refuses_a_line_break_after_return() {
    assert_refuses_break(&TypeScriptFormatSyntax, &TypeScriptFormatter);
}

#[test]
fn java_script_refuses_a_line_break_after_return() {
    assert_refuses_break(&JavaScriptFormatSyntax, &JavaScriptFormatter);
}

#[test]
fn formatter_keeps_return_and_its_expression_on_one_line() {
    let source = "function f() {\n  return someFunctionName(argumentOneValueWithLongName, \
                  argumentTwoValueLong, argumentThreeValueLonger, argumentFourValue);\n}\n";
    let options = FormatOptions::defaults(&TypeScriptFormatter.options());
    let FormatResult::Formatted(text) = TypeScriptFormatter.format(source, &options) else {
        panic!("not formatted");
    };
    assert!(
        text.contains("  return someFunctionName(\n    argumentOneValueWithLongName,"),
        "{text}"
    );
}

#[test]
fn comments_are_typed_as_comments() {
    let tree = TypeScriptFormatSyntax.parse("const a = 1; // note\n/* block */\n");
    let types: Vec<&str> = tree
        .tokens
        .iter()
        .map(|token| token.token_type.as_str())
        .collect();
    assert!(types.contains(&COMMENT), "{types:?}");
    assert!(!types.contains(&"WhiteSpaces") && !types.contains(&"LineTerminator"));
    assert_eq!(tree.error_line, None);
}

#[test]
fn syntax_error_line_is_the_first_error_line() {
    let tree = JavaScriptFormatSyntax.parse("const a = 1;\nfunction broken(a {\n}\n");
    assert_eq!(tree.error_line, Some(2));
}

#[test]
fn rule_kinds_are_listed_in_pre_order() {
    let tree = JavaScriptFormatSyntax.parse("a;\n");
    assert_eq!(tree.rules[0].kind, "program");
}

fn tabs() -> FormatOptions {
    FormatOptions::new(
        [
            ("line-width", "100"),
            ("indent-style", "tab"),
            ("indent-width", "2"),
            ("max-blank-lines", "1"),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect::<BTreeMap<_, _>>(),
    )
}

const TAB_SOURCE: &str = "function f() {\nreturn 1;\n}\n";
const TABBED: &str = "function f() {\n\treturn 1;\n}\n";

#[test]
fn type_script_indents_blocks_with_tabs() {
    let result = TypeScriptFormatter.format(TAB_SOURCE, &tabs());
    assert_eq!(result, FormatResult::Formatted(TABBED.to_owned()));
}

#[test]
fn java_script_indents_blocks_with_tabs() {
    let result = JavaScriptFormatter.format(TAB_SOURCE, &tabs());
    assert_eq!(result, FormatResult::Formatted(TABBED.to_owned()));
}

#[test]
fn both_formatters_declare_indent_style() {
    for formatter in [
        &TypeScriptFormatter as &dyn SourceFormatter,
        &JavaScriptFormatter,
    ] {
        let keys: Vec<String> = formatter
            .options()
            .iter()
            .map(|option| option.key().to_owned())
            .collect();
        assert_eq!(
            keys,
            [
                "line-width",
                "indent-style",
                "indent-width",
                "max-blank-lines"
            ]
        );
    }
}

#[test]
fn a_flow_file_is_refused_rather_than_stripped_of_its_types() {
    let source = "// @flow\nfunction f(a: number): string {\n  return String(a);\n}\n";
    let options = FormatOptions::defaults(&JavaScriptFormatter.options());
    let result = JavaScriptFormatter.format(source, &options);
    assert!(
        matches!(result, FormatResult::Refused { line: 2, .. }),
        "{result:?}"
    );
}

#[test]
fn template_literals_and_jsx_keep_their_inner_spacing() {
    let options = FormatOptions::defaults(&JavaScriptFormatter.options());
    let source = "const a  =  <div  className=\"x\" >  {`t  ${ b }`}  </div>;\n";
    let result = JavaScriptFormatter.format(source, &options);
    assert_eq!(
        result,
        FormatResult::Formatted(
            "const a = <div  className=\"x\" >  {`t  ${ b }`}  </div>;\n".to_owned()
        )
    );
}
