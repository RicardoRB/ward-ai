//! Every Rust format, syntax and rule fixture, formatted with three option sets, equals what the
//! 0.12.4 `ward format` wrote with the same options in an `.editorconfig`; a source it refuses is
//! refused with the same reason and line; a second run changes nothing. The goldens under
//! `tests/golden/format-rust/<group>/<name>.<variant>` hold the written text, `.refused` the reason
//! and line, and a missing golden means the source was already formatted.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::format::{FormatOptions, FormatResult, SourceFormatter};
use ward_analysis_engine::domain::format::FormatSafety;
use ward_frontend::infrastructure::format::rust::{RustFormatSyntax, RustFormatter};

const VARIANTS: [(&str, [(&str, &str); 4]); 3] = [
    (
        "default",
        [
            ("indent-width", "4"),
            ("indent-style", "space"),
            ("line-width", "100"),
            ("max-blank-lines", "1"),
        ],
    ),
    (
        "narrow",
        [
            ("indent-width", "2"),
            ("indent-style", "space"),
            ("line-width", "40"),
            ("max-blank-lines", "2"),
        ],
    ),
    (
        "tabs",
        [
            ("indent-width", "8"),
            ("indent-style", "tab"),
            ("line-width", "60"),
            ("max-blank-lines", "0"),
        ],
    ),
];

fn options(pairs: &[(&str, &str); 4]) -> FormatOptions {
    FormatOptions::new(
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect::<BTreeMap<_, _>>(),
    )
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sorted(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// (group, name, source): the inputs read in place, so no `.rs` copy sits under `crates`.
fn sources() -> Vec<(&'static str, String, String)> {
    let mut found = Vec::new();
    let format = repository().join("ward-frontend-antlr/src/test/resources/format/rust");
    for dir in sorted(&format) {
        let text = fs::read_to_string(format.join(&dir).join("input.rs")).unwrap();
        found.push(("format", format!("{dir}.rs"), text));
    }
    let syntax = repository().join("ward-frontend-antlr/src/test/resources/syntax/rust");
    for name in sorted(&syntax) {
        found.push(("syntax", name.clone(), fs::read_to_string(syntax.join(&name)).unwrap()));
    }
    let rules = repository().join("ward-cli/src/test/resources/rules/rust");
    for rule in sorted(&rules) {
        for name in sorted(&rules.join(&rule)).into_iter().filter(|n| n.ends_with(".rs")) {
            let text = fs::read_to_string(rules.join(&rule).join(&name)).unwrap();
            found.push(("rules", format!("{rule}-{name}"), text));
        }
    }
    found
}

/// What the 0.12.4 formatter wrote: the text, a refusal, or nothing for an unchanged source.
fn golden(group: &str, name: &str, variant: &str) -> FormatResult {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/format-rust")
        .join(group)
        .join(format!("{name}.{variant}"));
    let refused = PathBuf::from(format!("{}.refused", base.display()));
    if let Ok(text) = fs::read_to_string(&refused) {
        let (reason, line) = text.trim_end().split_once('\n').unwrap();
        return FormatResult::Refused {
            reason: reason.to_owned(),
            line: line.parse().unwrap(),
        };
    }
    fs::read_to_string(&base).map_or(FormatResult::Unchanged, FormatResult::Formatted)
}

#[test]
fn every_fixture_formats_as_the_java_formatter_does() {
    let syntax = RustFormatSyntax;
    let safety = FormatSafety::new(&syntax);
    let (mut matched, mut different) = (0, Vec::new());
    let all = sources();
    for (group, name, source) in &all {
        for (variant, pairs) in &VARIANTS {
            let ours = safety.format_safely(&RustFormatter, &options(pairs), source);
            let theirs = golden(group, name, variant);
            if ours == theirs {
                matched += 1;
            } else {
                different.push(format!("{group}/{name}.{variant}: {ours:?}\nvs {theirs:?}"));
            }
        }
    }
    assert!(
        different.is_empty(),
        "{matched} match, {} differ:\n{}",
        different.len(),
        different.join("\n")
    );
    assert_eq!(matched, all.len() * 3);
}

#[test]
fn a_second_run_changes_nothing() {
    let syntax = RustFormatSyntax;
    let safety = FormatSafety::new(&syntax);
    for (group, name, source) in sources() {
        for (variant, pairs) in &VARIANTS {
            let opts = options(pairs);
            if let FormatResult::Formatted(text) =
                safety.format_safely(&RustFormatter, &opts, &source)
            {
                let again = safety.format_safely(&RustFormatter, &opts, &text);
                assert_eq!(again, FormatResult::Unchanged, "{group}/{name}.{variant}");
            }
        }
    }
}

#[test]
fn the_formatter_declares_the_options_of_the_java_one() {
    let keys: Vec<String> = RustFormatter
        .options()
        .iter()
        .map(|o| o.key().to_owned())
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
