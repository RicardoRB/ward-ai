//! Clamps and bit masks that can never work.
use crate::domain::radix::HEX_RADIX;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_engine::domain::regex::Captures;

/// The groups of the mask pattern: the mask and the value.
const MASK_GROUP: usize = 1;

const VALUE_GROUP: usize = 3;

const EXPRESSION: &str = "expression";

fn pattern(source: &str) -> Builtin {
    Builtin::new(source)
}

fn bound(found: &Captures, group: usize) -> Option<i128> {
    found.text(group).parse().ok()
}

/// A `Math.max(Math.min(...))` clamp whose bounds are in the wrong order.
pub fn constant_clamp() -> FindBoxed {
    let max_of_min = pattern(
        "^Math\\.max\\(\\s*Math\\.min\\(\\s*[^,()]+,\\s*(-?\\d+)\\s*\\)\\s*,\\s*(-?\\d+)\\s*\\)$",
    );
    let min_of_max = pattern(
        "^Math\\.min\\(\\s*Math\\.max\\(\\s*[^,()]+,\\s*(-?\\d+)\\s*\\)\\s*,\\s*(-?\\d+)\\s*\\)$",
    );
    Box::new(move |root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .filter(|v| {
                let written = text(v.node);
                let written = written.trim();
                if let Some(found) = max_of_min.whole_captures(written) {
                    return bound(&found, 2) > bound(&found, 1);
                }
                min_of_max
                    .whole_captures(written)
                    .is_some_and(|found| bound(&found, 1) > bound(&found, 2))
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}

fn literal_value(written: &str) -> Option<u128> {
    let digits = written.trim_end_matches(['l', 'L']);
    match digits
        .strip_prefix("0x")
        .or_else(|| digits.strip_prefix("0X"))
    {
        Some(hex) => u128::from_str_radix(hex, HEX_RADIX).ok(),
        None => digits.parse().ok(),
    }
}

/// A `(x & mask) == value` comparison that can never be true because `value` has bits outside the mask.
pub fn bit_mask_comparison() -> FindBoxed {
    let comparison = pattern(
        "^\\(\\s*[^()]*&\\s*(0[xX][0-9a-fA-F]+|\\d+)[lL]?\\s*\\)\\s*(==|!=)\\s*(0[xX][0-9a-fA-F]+|\\d+)[lL]?$",
    );
    Box::new(move |root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .filter(|v| {
                let written = text(v.node);
                comparison
                    .whole_captures(written.trim())
                    .is_some_and(|found| {
                        let mask = literal_value(found.text(MASK_GROUP));
                        let value = literal_value(found.text(VALUE_GROUP));
                        matches!((mask, value), (Some(mask), Some(value)) if value & !mask != 0)
                    })
            })
            .map(|v| Hit::at(v.node.span))
            .collect()
    })
}
