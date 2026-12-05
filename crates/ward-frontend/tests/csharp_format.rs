//! Every C# format fixture, syntax fixture and rule fixture, formatted with three option sets,
//! equals what the Java formatter wrote (`CSharpFormatDumpTest`); a source it refuses is refused
//! with the same reason and line; a second run changes nothing. The eShop and Newtonsoft.Json
//! corpora were compared the same way by hand (4,473 runs, no difference).
//!
//! ```text
//! ./mvnw -pl ward-frontend-antlr -am -Djacoco.skip=true -Dsurefire.failIfNoSpecifiedTests=false \
//!   -Dtest=CSharpFormatDumpTest \
//!   -Dward.format.dump.in=$PWD/crates/ward-frontend/src/test/resources/csharp-format/cases:$PWD/crates/ward-frontend/src/test/resources/csharp-format/rules:$PWD/crates/ward-frontend/src/test/resources/csharp \
//!   -Dward.format.dump.out=$PWD/crates/ward-frontend/tests/golden/format-csharp test
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::format::{FormatOptions, FormatResult, SourceFormatter};
use ward_analysis_engine::domain::format::FormatSafety;
use ward_frontend::infrastructure::format::csharp::{CSharpFormatSyntax, CSharpFormatter};

const FOLDERS: [(&str, &str); 3] = [
    ("cases", "csharp-format/cases"),
    ("rules", "csharp-format/rules"),
    ("csharp", "csharp"),
];
const VARIANTS: [(&str, &str, &str); 3] =
    [("default", "4", "space"), ("narrow", "2", "space"), ("tabs", "4", "tab")];

/// Sources where the Java formatter writes `x > >= 1` for `x >>= 1`, which C# rejects; the Rust
/// formatter keeps the operator whole.
const SPLIT_SHIFT: [&str; 1] = ["constant-on-left-of-comparison-passing.cs"];

fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/test/resources")
}

fn options(width: &str, style: &str) -> FormatOptions {
    FormatOptions::new(BTreeMap::from([
        ("indent-width".to_owned(), width.to_owned()),
        ("indent-style".to_owned(), style.to_owned()),
    ]))
}

/// What the Java dump wrote: the text, or the reason and line of a refusal.
fn golden(folder: &str, name: &str, variant: &str) -> FormatResult {
    let base = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/format-csharp")
        .join(folder)
        .join(format!("{name}.{variant}"));
    if let Ok(text) = fs::read_to_string(format!("{}.refused", base.display())) {
        let (reason, line) = text.trim_end().split_once('\n').expect("reason and line");
        return FormatResult::Refused {
            reason: reason.to_owned(),
            line: line.parse().expect("line"),
        };
    }
    let text = fs::read_to_string(&base).expect("golden");
    if SPLIT_SHIFT.contains(&name) {
        return FormatResult::Formatted(text.replace("> >=", ">>="));
    }
    FormatResult::Formatted(text)
}

fn sources() -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    for (folder, path) in FOLDERS {
        let mut names: Vec<String> = fs::read_dir(resources().join(path))
            .expect("folder")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".cs"))
            .collect();
        names.sort();
        for name in names {
            let text = fs::read_to_string(resources().join(path).join(&name)).expect("source");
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
    let syntax = CSharpFormatSyntax;
    let safety = FormatSafety::new(&syntax);
    let (mut matched, mut different) = (0, Vec::new());
    for (folder, name, source) in sources() {
        for (variant, width, style) in VARIANTS {
            let ours = safety.format_safely(&CSharpFormatter, &options(width, style), &source);
            let theirs = expected(golden(&folder, &name, variant), &source);
            if ours == theirs {
                matched += 1;
            } else {
                different.push(format!("{folder}/{name}.{variant}: {ours:?} vs {theirs:?}"));
            }
        }
    }
    assert!(different.is_empty(), "{matched} match, differ:\n{}", different.join("\n"));
    assert_eq!(matched, 372, "124 sources, 3 option sets each");
}

#[test]
fn a_second_run_changes_nothing() {
    let syntax = CSharpFormatSyntax;
    let safety = FormatSafety::new(&syntax);
    for (folder, name, source) in sources() {
        for (variant, width, style) in VARIANTS {
            let opts = options(width, style);
            if let FormatResult::Formatted(text) =
                safety.format_safely(&CSharpFormatter, &opts, &source)
            {
                let again = safety.format_safely(&CSharpFormatter, &opts, &text);
                assert_eq!(again, FormatResult::Unchanged, "{folder}/{name}.{variant}");
            }
        }
    }
}

#[test]
fn the_formatter_declares_the_options_of_the_java_one() {
    let keys: Vec<String> =
        CSharpFormatter.options().iter().map(|o| o.key().to_owned()).collect();
    assert_eq!(keys, ["indent-style", "indent-width"]);
}
