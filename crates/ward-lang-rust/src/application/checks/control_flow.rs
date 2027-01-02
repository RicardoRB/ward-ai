//! The checks on arms, branches, ranges and operands.
use super::factories::{lint};
use crate::domain::lints::{arms, branches, evaluation_order, groupings, masks, numbers, ranges, redundant_comparisons};
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-reversed-empty-ranges".to_owned(), lint(ranges::reversed_empty)),
        ("rust-manual-range-patterns".to_owned(), lint(ranges::manual_range_patterns)),
        ("rust-match-same-arms".to_owned(), lint(arms::match_same_arms)),
        ("rust-min-max".to_owned(), lint(numbers::min_max)),
        ("rust-bad-bit-mask".to_owned(), lint(masks::bad_bit_mask)),
        ("rust-ineffective-bit-mask".to_owned(), lint(masks::ineffective_bit_mask)),
        ("rust-redundant-comparisons".to_owned(), lint(redundant_comparisons::redundant_comparisons)),
        ("rust-branches-sharing-code".to_owned(), lint(branches::branches_sharing_code)),
        ("rust-match-overlapping-arm".to_owned(), lint(arms::match_overlapping_arm)),
        ("rust-mixed-read-write-in-expression".to_owned(), lint(evaluation_order::mixed_read_write_in_expression)),
        ("rust-suspicious-operation-groupings".to_owned(), lint(groupings::suspicious_operation_groupings)),
    ]
}
