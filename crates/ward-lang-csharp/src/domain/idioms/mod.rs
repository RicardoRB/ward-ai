//! Syntax rules about how a declaration or a statement is written: names, `async` bodies, null
//! checks, pattern matching, constructors, fields and properties. Each function lists the spans to
//! report. Nothing here resolves a name outside the file, so a rule that needs another file is
//! silent when it cannot tell.

mod async_await;
mod auto_property;
mod coalesce;
mod keyword;
mod local_function;
mod native_call;
mod patterns;
mod readonly_field;
mod top_level;

/// The tree scans of the modules here, one table for each.
pub(super) const SCAN_GROUPS: &[&[(&str, TreeScan)]] = &[
    async_await::SCANS,
    auto_property::SCANS,
    coalesce::SCANS,
    keyword::SCANS,
    local_function::SCANS,
    native_call::SCANS,
    patterns::SCANS,
    readonly_field::SCANS,
    top_level::SCANS,
];

use crate::domain::syntax::TreeScan;
use crate::domain::syntax::tokens;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Whether the tokens under `node` are exactly `expected`.
fn is_tokens(node: &SyntaxNode, expected: &[&str]) -> bool {
    tokens(node).iter().map(String::as_str).eq(expected.iter().copied())
}
