//! The project checks of TypeScript and JavaScript rules: the dead-code checks that read every file
//! of the language at once, and the manifests of the project, as knip does.
pub mod binaries;
pub mod catalog;
pub mod cycles;
pub mod dependencies;
pub mod duplicates;
pub mod env_vars;
pub mod facts;
pub mod framework;
pub mod members;
pub mod ns_exports;
pub mod over_facts;
pub mod peers;
mod references;
pub(in crate::domain::checks) mod symbols;
pub mod tagged_imports;
pub mod tagged_uses;
pub mod unlisted;
pub mod unresolved;
pub mod unresolved_names;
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

/// A match in the manifest `path` at the key written at `line` and `column`, with `{value}` of
/// `message` replaced by `value`.
fn reported_at(path: &str, line: usize, column: usize, message: &str, value: &str) -> ProjectMatch {
    ProjectMatch {
        path: path.to_owned(),
        span: Span::new(line, column, line, column, 0, 0).ok(),
        message: message.replace(VALUE, value),
    }
}
