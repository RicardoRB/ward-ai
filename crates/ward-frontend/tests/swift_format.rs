//! Every Swift syntax and format fixture, formatted with three option sets, equals what the Java
//! formatter wrote (`SwiftFormatDumpTest`); a source it refuses is refused with the same reason
//! and line; a second run changes nothing.
//!
//! ```text
//! R=crates/ward-frontend/src/test/resources
//! ./mvnw -pl ward-frontend-antlr -am -Djacoco.skip=true -Dsurefire.failIfNoSpecifiedTests=false \
//!   -Dtest=SwiftFormatDumpTest -Dward.format.dump.in=$R/swift:$R/swift-format \
//!   -Dward.format.dump.out=crates/ward-frontend/tests/golden/format-swift test
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::format::{FormatOptions, FormatResult, SourceFormatter};
use ward_analysis_engine::domain::format::FormatSafety;
use ward_frontend::infrastructure::format::swift::{SwiftFormatSyntax, SwiftFormatter};

const FOLDERS: [&str; 2] = ["swift", "swift-format"];
const VARIANTS: [(&str, [(&str, &str); 4]); 3] = [
    (
        "default",
        [
            ("indent-width", "4"),
            ("indent-style", "space"),
            ("line-width", "100"),
            ("max-blank-lines", "2"),
        ],
    ),
    (
        "narrow",
        [
            ("indent-width", "2"),
            ("indent-style", "space"),
            ("line-width", "40"),
            ("max-blank-lines", "1"),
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

fn manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// What the Java dump wrote: the text, or the reason and line of a refusal; a text equal to the
/// source is `Unchanged`.
fn golden(folder: &str, name: &str, variant: &str, source: &str) -> FormatResult {
    let base = manifest()
        .join("tests/golden/format-swift")
        .join(folder)
        .join(format!("{name}.{variant}"));
    if let Ok(text) = fs::read_to_string(format!("{}.refused", base.display())) {
        let (reason, line) = text.trim_end().split_once('\n').unwrap();
        return FormatResult::Refused { reason: reason.to_owned(), line: line.parse().unwrap() };
    }
    match fs::read_to_string(base).unwrap() {
        text if text == source => FormatResult::Unchanged,
        text => FormatResult::Formatted(text),
    }
}

fn sources() -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    for folder in FOLDERS {
        let dir = manifest().join("src/test/resources").join(folder);
        let mut names: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".swift"))
            .collect();
        names.sort();
        for name in names {
            let text = fs::read_to_string(dir.join(&name)).unwrap();
            found.push((folder.to_owned(), name, text.replace("\r\n", "\n")));
        }
    }
    found
}

#[test]
fn every_fixture_formats_as_the_java_formatter_does() {
    let syntax = SwiftFormatSyntax;
    let safety = FormatSafety::new(&syntax);
    let (mut matched, mut refused, mut different) = (0, 0, Vec::new());
    for (folder, name, source) in sources() {
        for (variant, pairs) in &VARIANTS {
            let ours = safety.format_safely(&SwiftFormatter, &options(pairs), &source);
            let theirs = golden(&folder, &name, variant, &source);
            if matches!(theirs, FormatResult::Refused { .. }) {
                refused += 1;
            }
            if ours == theirs {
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
    assert_eq!((matched, refused), (249, 3), "83 sources, 3 option sets each");
}

#[test]
fn a_second_run_changes_nothing() {
    let syntax = SwiftFormatSyntax;
    let safety = FormatSafety::new(&syntax);
    for (folder, name, source) in sources() {
        for (variant, pairs) in &VARIANTS {
            let opts = options(pairs);
            if let FormatResult::Formatted(text) =
                safety.format_safely(&SwiftFormatter, &opts, &source)
            {
                let again = safety.format_safely(&SwiftFormatter, &opts, &text);
                assert_eq!(again, FormatResult::Unchanged, "{folder}/{name}.{variant}");
            }
        }
    }
}

#[test]
fn the_formatter_declares_the_options_of_the_java_one() {
    let keys: Vec<String> = SwiftFormatter
        .options()
        .iter()
        .map(|o| o.key().to_owned())
        .collect();
    assert_eq!(
        keys,
        ["line-width", "indent-style", "indent-width", "max-blank-lines"]
    );
}
