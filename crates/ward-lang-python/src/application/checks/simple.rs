//! The checks whose rule body is only a message.
use super::message_only;
use crate::domain::checks as c;
use crate::domain::checks::support::Find;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

const CHECKS: &[(&str, Find)] = &[
    ("stop-iteration-return", c::stop_iteration_return),
    ("useless-else-on-loop", c::useless_else_on_loop),
    ("self-assigning-variable", c::self_assigning_variable),
    ("collapsible-if", c::collapsible_if),
    ("global-variable-not-assigned", c::global_variable_not_assigned),
    ("except-order", c::except_order),
    ("fstring-docstring", c::fstring_docstring),
    ("star-unpack-limit", c::star_unpack_limit),
    ("import-self", c::import_self),
    ("index-range", c::index_range),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    CHECKS
        .iter()
        .map(|(name, find)| ((*name).to_owned(), message_only(*find)))
        .collect()
}
