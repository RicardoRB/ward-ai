//! The checks on generic parameters.
use super::factories::{lint};
use crate::domain::lints::{generics};
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-duplicate-underscore-argument".to_owned(), lint(generics::duplicate_underscore_argument)),
        ("rust-single-use-lifetimes".to_owned(), lint(generics::single_use_lifetimes)),
        ("rust-unused-lifetimes".to_owned(), lint(generics::unused_lifetimes)),
        ("rust-needless-lifetimes".to_owned(), lint(generics::needless_lifetimes)),
        ("rust-unused-type-parameters".to_owned(), lint(generics::unused_type_parameters)),
        ("rust-elidable-lifetime-names".to_owned(), lint(generics::elidable_lifetime_names)),
    ]
}
