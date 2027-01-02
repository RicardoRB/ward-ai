//! The checks on unsafe code, SQL and wakers.
use super::factories::{lint};
use crate::domain::lints::{sql_format, unsafe_blocks, wakers};
use crate::domain::lints;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody, forbidden_node};

/// A `forbidden-node` shape of a query handed a `format!`, kept where the text has a run-time value.
fn runtime_sql() -> CheckFactory {
    CheckFactory::with_modifiers(|body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(lints::without_constant_text(Box::new(inner))))
    })
}

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-sql-built-from-parameter".to_owned(), runtime_sql()),
        ("rust-sql-string-formatting".to_owned(), lint(sql_format::sql_string_formatting)),
        ("rust-undocumented-unsafe-blocks".to_owned(), lint(unsafe_blocks::scan)),
        ("rust-unnecessary-safety-comment".to_owned(), lint(unsafe_blocks::unnecessary_safety_comment)),
        ("rust-manual-noop-waker".to_owned(), lint(wakers::manual_noop_waker)),
    ]
}
