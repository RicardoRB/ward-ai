//! The checks of the strict rules for fragile code: a `compare_digest` argument that may be a
//! `str`, a hexadecimal width padded with spaces, and a flag parameter that picks a branch.
use super::message_only;
use crate::domain::checks as c;
use crate::domain::checks::support::Find;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::CheckFactory;

const CHECKS: &[(&str, Find)] = &[
    ("compare-digest-argument-not-bytes", c::compare_digest_argument_not_bytes),
    ("hex-format-width-without-zero-flag", c::hex_format_width_without_zero_flag),
    ("flag-parameter-only-selects-branch", c::flag_parameter_only_selects_branch),
];

pub(super) fn checks() -> BTreeMap<String, CheckFactory> {
    CHECKS
        .iter()
        .map(|(name, find)| ((*name).to_owned(), message_only(*find)))
        .collect()
}
