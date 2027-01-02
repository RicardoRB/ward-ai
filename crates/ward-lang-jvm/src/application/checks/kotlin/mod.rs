//! The checks of the Kotlin rules, one family per module as in the Java `Kotlin*Checks` classes.
mod bugs;
mod declarations;
mod linter;
mod scope;
mod style;
mod syntax_rows;
mod text;
mod tree;

use ward_analysis_engine::application::rule::CheckGroup;

/// The groups of the Kotlin checks.
pub(crate) fn groups() -> Vec<CheckGroup> {
    vec![
        CheckGroup::new("kotlin/bugs", bugs::checks()),
        CheckGroup::new("kotlin/declarations", declarations::checks()),
        CheckGroup::new("kotlin/linter", linter::checks()),
        CheckGroup::new("kotlin/scope", scope::checks()),
        CheckGroup::new("kotlin/style", style::checks()),
        CheckGroup::new("kotlin/syntax_rows", syntax_rows::checks()),
        CheckGroup::new("kotlin/text", text::checks()),
        CheckGroup::new("kotlin/tree", tree::checks()),
    ]
}
