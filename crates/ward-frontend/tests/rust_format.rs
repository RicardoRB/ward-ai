//! Every Rust format, syntax and rule fixture, formatted with three option sets, equals what the
//! 0.12.4 `ward format` wrote with the same options in an `.editorconfig`; a source it refuses is
//! refused with the same reason and line; a second run changes nothing. The goldens under
//! `tests/golden/format-rust/<group>/<name>.<variant>` hold the written text, `.refused` the reason
//! and line, and a missing golden means the source was already formatted.

mod format_common;

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::format::{FormatResult, FormatSyntax, SourceFormatter};
use ward_analysis_engine::domain::format::FormatSafety;
use format_common::{assert_a_second_run_changes_nothing, options, refusal};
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
    let format = repository().join("testdata/frontend-antlr/format/rust");
    for dir in sorted(&format) {
        let text = fs::read_to_string(format.join(&dir).join("input.rs")).unwrap();
        found.push(("format", format!("{dir}.rs"), text));
    }
    let syntax = repository().join("testdata/frontend-antlr/syntax/rust");
    for name in sorted(&syntax) {
        found.push(("syntax", name.clone(), fs::read_to_string(syntax.join(&name)).unwrap()));
    }
    let rules = repository().join("testdata/rules/rust");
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
    if let Some(refused) = refusal(&base) {
        return refused;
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
    let sources = sources().into_iter().map(|(folder, name, source)| (format!("{folder}/{name}"), source));
    assert_a_second_run_changes_nothing(&RustFormatter, &RustFormatSyntax, &VARIANTS, sources);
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

#[test]
fn the_syntax_lists_the_rules_of_the_tree_in_pre_order_with_their_lines() {
    let tree = RustFormatSyntax.parse("fn f() {\n    let x = 1;\n}\n");
    let rules: Vec<(&str, usize)> = tree.rules.iter().map(|r| (r.kind.as_str(), r.line)).collect();
    let head = [("crate", 1), ("item", 1), ("visItem", 1), ("function_", 1), ("functionQualifiers", 1)];
    assert_eq!(rules[..head.len()], head);
    assert!(rules.contains(&("letStatement", 2)), "{rules:?}");
    assert!(rules.windows(2).all(|pair| pair[0].1 <= pair[1].1), "{rules:?}");
}

#[test]
fn an_operator_after_a_comment_spaces_as_it_does_without_the_comment() {
    let source = "fn f(a: bool, b: i32, c: &i32) -> bool {\n    let d = b // left\n        - -b\n        /* times */\n        * *c;\n    let e = /* negated */ -1;\n    g(\n        // shared\n        &d,\n        // read\n        *c,\n    );\n    a\n        // not\n        && !(d > e)\n        // or\n        || !a\n}\n";
    let result = RustFormatter.format(source, &options(&VARIANTS[0].1));
    assert_eq!(result, FormatResult::Unchanged);
}

#[test]
fn an_operator_after_an_attribute_attaches_to_its_operand() {
    let source = "fn f(a: &u8, b: &u8) {\n    let all = [\n        #[cfg(unix)]\n        &a,\n        #[cfg(unix)] // why\n        *b,\n        #[cfg(unix)]\n        -1,\n    ];\n}\n";
    let result = RustFormatter.format(source, &options(&VARIANTS[0].1));
    assert_eq!(result, FormatResult::Unchanged);
}

#[test]
fn a_question_mark_after_a_block_touches_the_brace() {
    let source = "fn first(x: Option<u8>) -> Option<u8> {\n    let y = match x {\n        Some(v) => Some(v),\n        None => None,\n    } ?;\n    let z = if y > 1 { x } else { None } ?.max(1);\n    Some(z)\n}\n\nfn sized<T: ?Sized>(_: &T) {}\n";
    match RustFormatter.format(source, &options(&VARIANTS[0].1)) {
        FormatResult::Formatted(text) => assert_eq!(text, source.replace("} ?", "}?")),
        other => panic!("not formatted: {other:?}"),
    }
}
