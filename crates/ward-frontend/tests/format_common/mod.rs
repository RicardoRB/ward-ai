//! Helpers the format integration tests share: the option sets, the goldens that refuse a source,
//! and the check that a second run changes nothing.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::format::{
    FormatOptions, FormatResult, FormatSyntax, SourceFormatter,
};
use ward_analysis_engine::domain::format::FormatSafety;

/// The options of one variant, from its key and value pairs.
pub fn options<const N: usize>(pairs: &[(&str, &str); N]) -> FormatOptions {
    FormatOptions::new(
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect::<BTreeMap<_, _>>(),
    )
}

/// The refusal the golden at `base` records in its `.refused` file: the reason, then the line.
pub fn refusal(base: &Path) -> Option<FormatResult> {
    let text = fs::read_to_string(PathBuf::from(format!("{}.refused", base.display()))).ok()?;
    let (reason, line) = text.trim_end().split_once('\n').unwrap();
    Some(FormatResult::Refused {
        reason: reason.to_owned(),
        line: line.parse().unwrap(),
    })
}

/// Formats each `(label, source)` with each variant, and checks that what it wrote formats to
/// itself.
pub fn assert_a_second_run_changes_nothing<const N: usize>(
    formatter: &dyn SourceFormatter,
    syntax: &dyn FormatSyntax,
    variants: &[(&str, [(&str, &str); N])],
    sources: impl IntoIterator<Item = (String, String)>,
) {
    let safety = FormatSafety::new(syntax);
    for (label, source) in sources {
        for (variant, pairs) in variants {
            let opts = options(pairs);
            if let FormatResult::Formatted(text) = safety.format_safely(formatter, &opts, &source) {
                let again = safety.format_safely(formatter, &opts, &text);
                assert_eq!(again, FormatResult::Unchanged, "{label}.{variant}");
            }
        }
    }
}
