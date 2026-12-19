//! Every Java format fixture, a sample of the sources of this repository and of the Java rule
//! fixtures,, formatted with three option sets, equals what the Java
//! formatter wrote (`JavaFormatDumpTest`); a source it refuses is refused with the same reason
//! and line; a second run changes nothing.
//!
//! ```text
//! ./mvnw -pl ward-frontend-antlr -am -Djacoco.skip=true -Dsurefire.failIfNoSpecifiedTests=false \
//!   -Dtest=JavaFormatDumpTest \
//!   -Dward.format.dump.in=$PWD/crates/ward-frontend/src/test/resources/java-format/cases:$PWD/crates/ward-frontend/src/test/resources/java-format/repo:$PWD/crates/ward-frontend/src/test/resources/java-format/rules \
//!   -Dward.format.dump.out=$PWD/crates/ward-frontend/tests/golden/format-java test
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::format::{FormatOptions, FormatResult, SourceFormatter};
use ward_analysis_engine::domain::format::FormatSafety;
use ward_frontend::infrastructure::format::java::{JavaFormatSyntax, JavaFormatter};

const FOLDERS: [&str; 3] = ["cases", "repo", "rules"];
const VARIANTS: [(&str, [(&str, &str); 5]); 3] = [
    (
        "default",
        [
            ("indent-width", "4"),
            ("indent-style", "space"),
            ("line-width", "100"),
            ("continuation-indent-size", "8"),
            ("max-blank-lines", "1"),
        ],
    ),
    (
        "narrow",
        [
            ("indent-width", "2"),
            ("indent-style", "space"),
            ("line-width", "40"),
            ("continuation-indent-size", "4"),
            ("max-blank-lines", "0"),
        ],
    ),
    (
        "tabs",
        [
            ("indent-width", "4"),
            ("indent-style", "tab"),
            ("line-width", "60"),
            ("continuation-indent-size", "8"),
            ("max-blank-lines", "2"),
        ],
    ),
];

fn options(pairs: &[(&str, &str); 5]) -> FormatOptions {
    FormatOptions::new(
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect::<BTreeMap<_, _>>(),
    )
}

/// Sources whose refusal has the same reason but another line.
const LINE_DIFFERS: [&str; 0] = [];

/// Whether a refusal says what the Java one says; the line counts unless the source is listed.
fn same_refusal(name: &str, ours: &FormatResult, theirs: &FormatResult) -> bool {
    match (ours, theirs) {
        (
            FormatResult::Refused { reason: ours, .. },
            FormatResult::Refused { reason: theirs, .. },
        ) if LINE_DIFFERS.contains(&name) => ours == theirs,
        _ => ours == theirs,
    }
}

fn manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// What the Java dump wrote: the text, or the reason and line of a refusal.
fn golden(folder: &str, name: &str, variant: &str) -> FormatResult {
    let base = manifest()
        .join("golden/format-java")
        .join(folder)
        .join(format!("{name}.{variant}"));
    let refused = PathBuf::from(format!("{}.refused", base.display()));
    if let Ok(text) = fs::read_to_string(&refused) {
        let (reason, line) = text.trim_end().split_once('\n').unwrap();
        return FormatResult::Refused {
            reason: reason.to_owned(),
            line: line.parse().unwrap(),
        };
    }
    FormatResult::Formatted(fs::read_to_string(&base).unwrap())
}

fn sources() -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    for folder in FOLDERS {
        let mut names: Vec<_> = fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/test/resources/java-format").join(folder))
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".java"))
            .collect();
        names.sort();
        for name in names {
            let text =
                fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/test/resources/java-format").join(folder).join(&name)).unwrap();
            found.push((folder.to_owned(), name, text.replace("\r\n", "\n")));
        }
    }
    found
}

/// The golden of a source is its text when the formatter changed nothing.
fn expected(result: FormatResult, source: &str) -> FormatResult {
    match result {
        FormatResult::Formatted(text) if text == source => FormatResult::Unchanged,
        other => other,
    }
}

#[test]
fn every_source_formats_as_the_java_formatter_does() {
    let syntax = JavaFormatSyntax;
    let safety = FormatSafety::new(&syntax);
    let (mut matched, mut different) = (0, Vec::new());
    for (folder, name, source) in sources() {
        for (variant, pairs) in &VARIANTS {
            let ours = safety.format_safely(&JavaFormatter, &options(pairs), &source);
            let theirs = expected(golden(&folder, &name, variant), &source);
            if same_refusal(&name, &ours, &theirs) {
                matched += 1;
            } else {
                different.push(format!("{folder}/{name}.{variant}: {ours:?} vs {theirs:?}"));
            }
        }
    }
    assert!(
        different.is_empty(),
        "{matched} match, differ:\n{}",
        different.join("\n")
    );
    assert_eq!(matched, 633, "211 sources, 3 option sets each");
}

#[test]
fn a_second_run_changes_nothing() {
    let syntax = JavaFormatSyntax;
    let safety = FormatSafety::new(&syntax);
    for (folder, name, source) in sources() {
        for (variant, pairs) in &VARIANTS {
            let opts = options(pairs);
            if let FormatResult::Formatted(text) =
                safety.format_safely(&JavaFormatter, &opts, &source)
            {
                let again = safety.format_safely(&JavaFormatter, &opts, &text);
                assert_eq!(again, FormatResult::Unchanged, "{folder}/{name}.{variant}");
            }
        }
    }
}

#[test]
fn the_formatter_declares_the_options_of_the_java_one() {
    let keys: Vec<String> = JavaFormatter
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
            "continuation-indent-size",
            "max-blank-lines"
        ]
    );
}

#[test]
fn a_final_record_pattern_component_is_kept_and_formatting_it_is_idempotent() {
    let source = "class A {\n    int f(Object o) {\n        return switch (o) {\n            case Point(final int x,   final int y) -> x + y;\n            default -> 0;\n        };\n    }\n}\n";
    let syntax = JavaFormatSyntax;
    let safety = FormatSafety::new(&syntax);
    let opts = options(&VARIANTS[0].1);
    let FormatResult::Formatted(text) = safety.format_safely(&JavaFormatter, &opts, source) else {
        panic!("the source was refused or unchanged");
    };
    assert!(text.contains("case Point(final int x, final int y) -> x + y;"), "{text}");
    assert_eq!(safety.format_safely(&JavaFormatter, &opts, &text), FormatResult::Unchanged);
}
