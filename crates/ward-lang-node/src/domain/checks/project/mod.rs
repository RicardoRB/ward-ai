//! The project checks of TypeScript and JavaScript rules: the dead-code checks that read every file
//! of the language at once, as knip does.
pub mod duplicates;
pub mod members;
pub mod unresolved;
pub mod unused_exports;
pub mod unused_files;

use ward_analysis_api::domain::ir::Span;
use ward_analysis_engine::domain::rule::ProjectMatch;

const VALUE: &str = "{value}";

/// A match in `path` at `span`, with `{value}` of `message` replaced by `value`.
fn reported(path: &str, span: Span, message: &str, value: &str) -> ProjectMatch {
    ProjectMatch {
        path: path.to_owned(),
        span: Some(span),
        message: message.replace(VALUE, value),
    }
}
