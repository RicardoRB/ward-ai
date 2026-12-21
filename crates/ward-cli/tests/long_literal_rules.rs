//! Runs every bundled rule of a language over a file whose string literals are very long, as
//! generated test data is. A regular expression that recurses once per character of a literal
//! overflows the stack there (#564, #565), so a rule that reads a literal must loop over it. The
//! bundled toolkit is the engine the `ward` gate runs, with every check provider and frontend.
//! Swift has its own test in `ward-lang-swift` (`every_swift_rule_reads_a_very_long_string_literal`).
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::domain::rule::{RuleDefinition, RuleRunResult};
use ward_cli::infrastructure::analysis::bundled_toolkit;

const REPEATS: usize = 100_000;

const JAVA: &str = r"class LongLiteral {
  private static final String DATA = LITERAL;
  private final StringBuilder builder = new StringBuilder();

  boolean run(final String input, final Object other) {
    builder.append(LITERAL);
    builder.append(LITERAL).append(input);
    if (input.equals(LITERAL) || other == null) {
      return input.matches(LITERAL);
    }
    System.out.println(String.format(LITERAL, input));
    return send(LITERAL) && send(LITERAL.getBytes()) && DATA.isEmpty();
  }

  private boolean send(final Object value) {
    return value != null;
  }
}
";

const KOTLIN: &str = r#"package sample

const val DATA = LITERAL

class LongLiteral(private val builder: StringBuilder) {
    fun run(input: String, other: Any?): Boolean {
        builder.append(LITERAL)
        builder.append(LITERAL).append(input)
        if (input == LITERAL || other == null) {
            return input.matches(Regex(LITERAL))
        }
        println(String.format(LITERAL, input) + "$input ${input.length}")
        return send(LITERAL) && send(LITERAL.toByteArray()) && DATA.isEmpty()
    }

    private fun send(value: Any?): Boolean = value != null
}
"#;

const CSHARP: &str = r#"// <copyright file="LongLiteral.cs" company="Demo">
// Copyright (c) Demo. All rights reserved.
// </copyright>
// <summary>Holds very long literals.</summary>

using System;
using System.Globalization;

namespace Demo;

/// <summary>Holds very long literals.</summary>
public sealed class LongLiteral
{
    private readonly string data = LITERAL;

    /// <summary>Reads the literals.</summary>
    /// <param name="input">The text to compare.</param>
    /// <param name="other">Any object.</param>
    /// <returns>Whether the literals were read.</returns>
    public bool Run(string input, object other)
    {
        var parts = new System.Collections.Generic.List<string> { LITERAL, LITERAL + input };
        if (input == LITERAL || other is null)
        {
            return input.Contains(LITERAL);
        }
        Console.WriteLine(string.Format(CultureInfo.InvariantCulture, LITERAL, input));
        var raw = RAW;
        return Send(LITERAL) && Send(LITERAL.Length) && data.Length > 0 && raw.Length > 0;
    }

    private static bool Send(object value) => $"{value}" != LITERAL;
}
"#;

const RUST: &str = r#"use std::fmt::Write;

struct LongLiteral {
    data: &'static str,
}

impl LongLiteral {
    fn run(&self, input: &str, other: Option<u8>) -> bool {
        let mut parts: Vec<String> = Vec::new();
        parts.push(LITERAL.to_string());
        parts.push(format!("{}{}", LITERAL, input));
        if input == LITERAL || other.is_none() {
            return input.contains(LITERAL);
        }
        let raw = r#LITERAL#;
        let bytes = bLITERAL;
        println!(LITERAL, input);
        let url = send(LITERAL) && send(LITERAL) && self.data.is_empty();
        url && raw.len() > bytes.len()
    }
}

fn send(value: &str) -> bool {
    value != LITERAL
}
"#;

fn literal() -> String {
    format!("\"{}\"", "a\\n".repeat(REPEATS))
}

/// Every bundled rule of `language` over `text`, as the file `name`.
fn run(language: AnalysisLanguage, name: &str, text: &str) -> (Vec<RuleDefinition>, RuleRunResult) {
    let toolkit = bundled_toolkit();
    assert!(toolkit.catalog_errors.is_empty(), "{:?}", toolkit.catalog_errors);
    let rules: Vec<RuleDefinition> = toolkit.catalog.into_iter().filter(|rule| rule.covers(language)).collect();
    let unit = SourceUnit::new(name, language, text).expect("unit");
    let result = toolkit.engine.run(std::slice::from_ref(&unit), &toolkit.frontends, &rules);
    (rules, result)
}

#[test]
fn every_java_rule_reads_a_very_long_string_literal() {
    let (rules, result) = run(AnalysisLanguage::Java, "LongLiteral.java", &JAVA.replace("LITERAL", &literal()));
    assert!(!rules.is_empty());
    assert!(result.execution_errors().is_empty(), "{:?}", result.execution_errors());
}

#[test]
fn every_kotlin_rule_reads_a_very_long_string_literal() {
    let (rules, result) = run(AnalysisLanguage::Kotlin, "LongLiteral.kt", &KOTLIN.replace("LITERAL", &literal()));
    assert!(!rules.is_empty());
    assert!(result.execution_errors().is_empty(), "{:?}", result.execution_errors());
}

#[test]
fn every_csharp_rule_reads_a_very_long_string_literal_and_a_very_long_raw_literal() {
    let raw = format!("\"\"\"\n{}\"\"\"", "line of a raw literal\n".repeat(REPEATS));
    let text = CSHARP.replace("LITERAL", &literal()).replace("RAW", &raw);
    let (rules, result) = run(AnalysisLanguage::CSharp, "LongLiteral.cs", &text);
    assert!(!rules.is_empty());
    assert!(result.execution_errors().is_empty(), "{:?}", result.execution_errors());
    let findings: Vec<&str> = result.findings().iter().map(|finding| finding.rule_id()).collect();
    // The raw literal spans 100,000 lines, so the file and the method that hold it are long.
    assert_eq!(findings, ["ward:csharp/file-length", "ward:csharp/method-length"]);
}

#[test]
fn the_rust_frontend_and_every_rust_rule_read_a_very_long_string_literal() {
    let text = RUST.replace("LITERAL", &literal());
    let toolkit = bundled_toolkit();
    let rust = toolkit.frontends.iter().find(|support| support.language() == AnalysisLanguage::Rust).expect("rust frontend");
    let unit = SourceUnit::new("LongLiteral.rs", AnalysisLanguage::Rust, &text).expect("unit");
    let parsed = rust.frontend().parse(&unit);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let scopes = rust.scopes().expect("rust scopes").analyze(&unit, &parsed.tree);
    assert!(!scopes.references().is_empty());
    assert_eq!(rust.flow().expect("rust flow").lower(&unit, &parsed.tree).graphs.len(), 2);
    let (rules, result) = run(AnalysisLanguage::Rust, "LongLiteral.rs", &text);
    assert!(!rules.is_empty());
    assert!(result.execution_errors().is_empty(), "{:?}", result.execution_errors());
}
