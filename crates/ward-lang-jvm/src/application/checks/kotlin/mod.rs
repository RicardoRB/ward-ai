//! The checks of the Kotlin rules, one family per module as in the Java `Kotlin*Checks` classes.
mod bugs;
mod declarations;
mod linter;
mod scope;
mod style;
mod syntax_rows;
mod text;
mod tree;

use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

/// Every Kotlin check, by name.
pub(crate) fn checks() -> BTreeMap<String, CheckFactory> {
    let mut all = BTreeMap::new();
    all.extend(bugs::checks());
    all.extend(declarations::checks());
    all.extend(linter::checks());
    all.extend(scope::checks());
    all.extend(style::checks());
    all.extend(syntax_rows::checks());
    all.extend(text::checks());
    all.extend(tree::checks());
    all
}
