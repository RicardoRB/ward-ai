//! Every Kotlin format and syntax fixture, formatted with three option sets, equals what the Java
//! formatter wrote (`KotlinFormatDumpTest`); a source it refuses is refused with the same reason
//! and line; a second run changes nothing. `WARD_KOTLIN_FORMAT_GOLDEN=1` runs the same comparison
//! over the fixed folders `target/corpus/out/kotlin` (sources) and `target/corpus/kotlin-format`
//! (the dump `KotlinFormatDumpTest` wrote for them).
//!
//! ```text
//! ./mvnw -pl ward-frontend-antlr -Djacoco.skip=true -Dsurefire.failIfNoSpecifiedTests=false \
//!   -Dtest=KotlinFormatDumpTest \
//!   -Dward.format.dump.in=crates/ward-frontend/tests/fixtures/kotlin-format:crates/ward-frontend/src/test/resources/kotlin \
//!   -Dward.format.dump.out=crates/ward-frontend/tests/golden/format test
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::format::{FormatOptions, FormatResult, SourceFormatter};
use ward_analysis_engine::domain::format::FormatSafety;
use ward_frontend::infrastructure::format::kotlin::{KotlinFormatSyntax, KotlinFormatter};

const VARIANTS: [(&str, [(&str, &str); 5]); 3] = [
    (
        "default",
        [
            ("indent-width", "4"),
            ("indent-style", "space"),
            ("line-width", "100"),
            ("max-blank-lines", "1"),
            ("continuation-indent-size", "8"),
        ],
    ),
    (
        "narrow",
        [
            ("indent-width", "2"),
            ("indent-style", "space"),
            ("line-width", "40"),
            ("max-blank-lines", "2"),
            ("continuation-indent-size", "4"),
        ],
    ),
    (
        "tabs",
        [
            ("indent-width", "4"),
            ("indent-style", "tab"),
            ("line-width", "60"),
            ("max-blank-lines", "0"),
            ("continuation-indent-size", "4"),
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

fn crate_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// The folders of the committed dump: each source folder and its golden folder.
fn committed() -> Vec<(PathBuf, PathBuf)> {
    let golden = crate_root().join("tests/golden/format");
    vec![
        (
            crate_root().join("tests/fixtures/kotlin-format"),
            golden.join("kotlin-format"),
        ),
        (
            crate_root().join("src/test/resources/kotlin"),
            golden.join("kotlin"),
        ),
    ]
}

/// What the Java dump wrote: the text, or the reason and line of a refusal.
fn golden(folder: &Path, name: &str, variant: &str) -> FormatResult {
    let base = folder.join(format!("{name}.{variant}"));
    let refused = PathBuf::from(format!("{}.refused", base.display()));
    if let Ok(text) = fs::read_to_string(&refused) {
        let (reason, line) = text.trim_end().split_once('\n').expect("reason and line");
        return FormatResult::Refused {
            reason: reason.to_owned(),
            line: line.parse().expect("line"),
        };
    }
    FormatResult::Formatted(fs::read_to_string(&base).expect("golden"))
}

/// Every `.kt` and `.kts` file below `root`, by its path relative to it.
fn sources(root: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    collect(root, root, &mut found);
    found.sort();
    found
}

fn collect(root: &Path, dir: &Path, found: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(dir).expect("folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(root, &path, found);
        } else if path.extension().is_some_and(|e| e == "kt" || e == "kts") {
            let name = path
                .strip_prefix(root)
                .expect("below root")
                .display()
                .to_string();
            let text = fs::read_to_string(&path)
                .expect("source")
                .replace("\r\n", "\n");
            found.push((name, text));
        }
    }
}

/// The golden of a source is its text when the formatter changed nothing.
fn expected(result: FormatResult, source: &str) -> FormatResult {
    match result {
        FormatResult::Formatted(text) if text == source => FormatResult::Unchanged,
        other => other,
    }
}

/// The number of runs that match the dump, and a line for each that differs.
fn compare(folders: &[(PathBuf, PathBuf)]) -> (usize, Vec<String>) {
    let syntax = KotlinFormatSyntax;
    let safety = FormatSafety::new(&syntax);
    let (mut matched, mut different) = (0, Vec::new());
    for (sources_root, golden_root) in folders {
        for (name, source) in sources(sources_root) {
            for (variant, pairs) in &VARIANTS {
                let ours = safety.format_safely(&KotlinFormatter, &options(pairs), &source);
                let theirs = expected(golden(golden_root, &name, variant), &source);
                if ours == theirs {
                    matched += 1;
                } else {
                    different.push(format!("{name}.{variant}: {ours:?} vs {theirs:?}"));
                }
            }
        }
    }
    (matched, different)
}

#[test]
fn every_fixture_formats_as_the_java_formatter_does() {
    let (matched, different) = compare(&committed());
    assert!(
        different.is_empty(),
        "{matched} match, {} differ:\n{}",
        different.len(),
        different.join("\n")
    );
    assert_eq!(matched, 120, "40 sources, 3 option sets each");
}

#[test]
fn every_kotlin_file_of_a_dump_folder_formats_as_its_golden() {
    if std::env::var_os("WARD_KOTLIN_FORMAT_GOLDEN").is_none() {
        return;
    }
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/corpus");
    let (matched, different) = compare(&[(base.join("out/kotlin"), base.join("kotlin-format"))]);
    assert!(
        different.is_empty(),
        "{matched} match, {} differ:\n{}",
        different.len(),
        different.join("\n")
    );
}

#[test]
fn a_second_run_changes_nothing() {
    let syntax = KotlinFormatSyntax;
    let safety = FormatSafety::new(&syntax);
    for (sources_root, _) in committed() {
        for (name, source) in sources(&sources_root) {
            for (variant, pairs) in &VARIANTS {
                let opts = options(pairs);
                if let FormatResult::Formatted(text) =
                    safety.format_safely(&KotlinFormatter, &opts, &source)
                {
                    let again = safety.format_safely(&KotlinFormatter, &opts, &text);
                    assert_eq!(again, FormatResult::Unchanged, "{name}.{variant}");
                }
            }
        }
    }
}

#[test]
fn the_formatter_declares_the_options_of_the_java_one() {
    let keys: Vec<String> = KotlinFormatter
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
            "max-blank-lines",
            "continuation-indent-size"
        ]
    );
}
