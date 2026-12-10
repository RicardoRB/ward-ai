//! Formats one file: runs the formatter through the safety checks, applies the file layout, and
//! compares the result with the file. The file is written only when the caller asks for it.

use super::outcome::{FormatFileOutcome, Verdict};
use crate::domain::config::WardError;
use crate::domain::format::{self, FormatTarget, SourceReader, SourceSink};
use std::path::Path;
use ward_analysis_api::domain::format::FormatResult;
use ward_analysis_engine::domain::format::{FormatSafety, FormatterEntry};

/// The message of a finding for a file that the formatter would change.
pub(super) const NOT_FORMATTED: &str = "file is not formatted";
/// The reason a symbolic link is refused: the link is never replaced by a regular file.
const SYMBOLIC_LINK: &str = "symbolic link, not rewritten";
const NO_LINE: usize = 0;

/// Formats one file and reports what happened to it. A read, write or configuration problem is
/// reported as a failed outcome, never raised.
pub(super) fn process(
    root: &Path,
    target: &FormatTarget,
    entry: &FormatterEntry,
    files: (&dyn SourceReader, &dyn SourceSink),
    write: bool,
) -> FormatFileOutcome {
    evaluate(root, target, entry, files, write).unwrap_or_else(|error| {
        log::debug!("event=format-failed");
        FormatFileOutcome::new(&target.relative_path, Verdict::Failed, NO_LINE, &error.0)
    })
}

fn evaluate(
    root: &Path,
    target: &FormatTarget,
    entry: &FormatterEntry,
    (reader, sink): (&dyn SourceReader, &dyn SourceSink),
    write: bool,
) -> Result<FormatFileOutcome, WardError> {
    let path = target.relative_path.as_str();
    let original = reader.read(&root.join(path))?;
    let lf = original.text.replace("\r\n", "\n");
    let safety = FormatSafety::new(entry.syntax.as_ref());
    let result = safety.format_safely(entry.formatter.as_ref(), &target.settings.options, &lf);
    let formatted = match result {
        FormatResult::Refused { reason, line } => {
            return Ok(FormatFileOutcome::new(path, Verdict::Refused, line, &reason));
        }
        FormatResult::Formatted(text) => text,
        FormatResult::Unchanged => lf,
    };
    let layout = &target.settings.layout;
    let laid = format::apply(&formatted, layout, format::line_ending_of(&original.text));
    let bom = format::byte_order_mark(layout, original.byte_order_mark);
    if laid == original.text && bom == original.byte_order_mark {
        return Ok(FormatFileOutcome::new(path, Verdict::Unchanged, NO_LINE, ""));
    }
    let line = format::first_different_line(&original.text, &laid);
    if !write {
        return Ok(FormatFileOutcome::new(path, Verdict::NeedsFormatting, line, NOT_FORMATTED));
    }
    if original.symbolic_link {
        return Ok(FormatFileOutcome::new(path, Verdict::Refused, line, SYMBOLIC_LINK));
    }
    sink.persist(&root.join(path), &laid, bom)?;
    Ok(FormatFileOutcome::new(path, Verdict::Written, line, ""))
}
