//! The factories of the TypeScript lint checks, ports of typescript-eslint rules: the syntax
//! checks without options, those whose options change what they report, and the typed ones.

mod syntax;
mod typed;

use super::message_only;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

/// The checks of this family by name.
pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut checks = syntax::checks();
    checks.extend(typed::checks());
    checks
}
