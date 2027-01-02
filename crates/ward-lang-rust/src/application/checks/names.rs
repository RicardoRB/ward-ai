//! The checks on names, bindings and recursion.
use super::factories::{lint};
use crate::domain::lints::{bindings, labels, recursion, recursion_params, shadowing, similar_names, single_call, type_complexity};
use ward_analysis_engine::application::rule::{CheckFactory};

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-unconditional-recursion".to_owned(), lint(recursion::scan)),
        ("rust-unused-labels".to_owned(), lint(labels::unused)),
        ("rust-many-single-char-names".to_owned(), lint(bindings::many_single_char_names)),
        ("rust-type-complexity".to_owned(), lint(type_complexity::type_complexity)),
        ("rust-similar-names".to_owned(), lint(similar_names::similar_names)),
        ("rust-single-call-fn".to_owned(), lint(single_call::single_call_fn)),
        ("rust-only-used-in-recursion".to_owned(), lint(recursion_params::only_used_in_recursion)),
        ("rust-self-only-used-in-recursion".to_owned(), lint(recursion_params::self_only_used_in_recursion)),
        ("rust-shadow-unrelated".to_owned(), lint(shadowing::shadow_unrelated)),
    ]
}
