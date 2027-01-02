//! The checks on shape rules whose matches a lint scan exempts.
use crate::domain::lints;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody, forbidden_node};

/// A `forbidden-node` shape whose matches the rest of the file can excuse.
fn exempting(exempt: lints::Exempt) -> CheckFactory {
    CheckFactory::with_modifiers(move |body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(lints::exempting(Box::new(inner), exempt)))
    })
}

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-redundant-locals".to_owned(), exempting(lints::moves_into_blocks)),
        ("rust-uninit-assumed-init".to_owned(), exempting(lints::arrays_of_uninit)),
        ("rust-mut-range-bound".to_owned(), exempting(lints::writes_that_leave)),
        ("rust-manual-range-contains".to_owned(), exempting(lints::float_constant_bounds)),
        ("rust-arithmetic-side-effects".to_owned(), exempting(lints::exact_arithmetic)),
        ("rust-min-ident-chars".to_owned(), exempting(lints::trait_parameter_names)),
        ("rust-into-iter-without-iter".to_owned(), exempting(lints::private_iterables)),
        ("rust-must-use-candidate".to_owned(), exempting(lints::must_use_returns)),
        ("rust-range-minus-one".to_owned(), exempting(lints::ranges_of_fixed_type)),
        ("rust-range-plus-one".to_owned(), exempting(lints::ranges_of_fixed_type)),
        ("rust-mutex-atomic".to_owned(), exempting(lints::beside_condvar)),
        ("rust-trivially-copy-pass-by-ref".to_owned(), exempting(lints::returned_references)),
        ("rust-iter-on-single-items".to_owned(), exempting(lints::mixed_branches)),
        ("rust-iter-on-empty-collections".to_owned(), exempting(lints::mixed_branches)),
    ]
}
