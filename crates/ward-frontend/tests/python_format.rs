//! Every Python syntax and format fixture, formatted with three option sets, equals what the Java
//! formatter wrote (`PythonFormatDumpTest`); a source it refuses is refused with the same reason
//! and line; a second run changes nothing.
//!
//! ```text
//! ./mvnw -pl ward-frontend-antlr -am -Djacoco.skip=true -Dsurefire.failIfNoSpecifiedTests=false \
//!   -Dtest=PythonFormatDumpTest \
//!   -Dward.format.dump.in=crates/ward-frontend/tests/fixtures/python:crates/ward-frontend/tests/fixtures/format \
//!   -Dward.format.dump.out=crates/ward-frontend/tests/golden/format test
//! ```

mod format_common;
mod variants;
mod same_refusal;

use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::format::{FormatResult, SourceFormatter};
use ward_analysis_engine::domain::format::FormatSafety;
use variants::VARIANTS;
use format_common::{assert_a_second_run_changes_nothing, options, refusal};
use same_refusal::{expected, same_refusal};
use ward_frontend::infrastructure::format::python::{PythonFormatSyntax, PythonFormatter};

const FOLDERS: [&str; 2] = ["python", "format"];
/// Sources whose refusal has the Java reason but another line: tree-sitter reports an unclosed
/// bracket where it opens (line 1), `Python3Parser` at the end of the file (line 3).
const LINE_DIFFERS: [&str; 1] = ["refused-unclosed-bracket.py"];

fn manifest() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// What the Java dump wrote: the text, or the reason and line of a refusal.
fn golden(folder: &str, name: &str, variant: &str) -> FormatResult {
    let base = manifest()
        .join("golden/format")
        .join(folder)
        .join(format!("{name}.{variant}"));
    if let Some(refused) = refusal(&base) {
        return refused;
    }
    FormatResult::Formatted(fs::read_to_string(&base).unwrap())
}

fn sources() -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    for folder in FOLDERS {
        let mut names: Vec<_> = fs::read_dir(manifest().join("fixtures").join(folder))
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".py"))
            .collect();
        names.sort();
        for name in names {
            let text =
                fs::read_to_string(manifest().join("fixtures").join(folder).join(&name)).unwrap();
            found.push((folder.to_owned(), name, text.replace("\r\n", "\n")));
        }
    }
    found
}

#[test]
fn every_fixture_formats_as_the_java_formatter_does() {
    let syntax = PythonFormatSyntax;
    let safety = FormatSafety::new(&syntax);
    let (mut matched, mut different) = (0, Vec::new());
    for (folder, name, source) in sources() {
        for (variant, pairs) in &VARIANTS {
            let ours = safety.format_safely(&PythonFormatter, &options(pairs), &source);
            let theirs = expected(golden(&folder, &name, variant), &source);
            if same_refusal(&LINE_DIFFERS, &name, &ours, &theirs) {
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
    assert_eq!(matched, 141, "47 sources, 3 option sets each");
}

#[test]
fn a_second_run_changes_nothing() {
    let sources = sources().into_iter().map(|(folder, name, source)| (format!("{folder}/{name}"), source));
    assert_a_second_run_changes_nothing(&PythonFormatter, &PythonFormatSyntax, &VARIANTS, sources);
}

#[test]
fn the_formatter_declares_the_options_of_the_java_one() {
    let keys: Vec<String> = PythonFormatter
        .options()
        .iter()
        .map(|o| o.key().to_owned())
        .collect();
    assert_eq!(
        keys,
        [
            "indent-width",
            "indent-style",
            "line-width",
            "max-blank-lines"
        ]
    );
}
