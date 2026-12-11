//! The declarative checks that only Rust rules use, and the providers a Rust run registers.
pub mod taint;

use crate::domain::lints;
use crate::domain::typed::{ForKvMapCheck, GetFirstCheck, LenZeroCheck, MapCloneCheck, RedundantClosureCheck};
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{
    BuiltCheck, CheckFactory, CheckProvider, CoreCheckProvider, RuleBody,
};
use ward_analysis_engine::domain::check::RuleCheck;

/// The checks of the Rust module.
#[derive(Debug, Clone, Copy, Default)]
pub struct RustCheckProvider;

fn message_only(build: fn(String) -> Box<dyn RuleCheck>) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| Ok(BuiltCheck::Unit(build(body.required("message")?))))
}

impl CheckProvider for RustCheckProvider {
    fn name(&self) -> &str {
        "rust"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        BTreeMap::from([
            ("rust-dead-code".to_owned(), message_only(lints::dead_code)),
            ("rust-named-arguments-used-positionally".to_owned(), message_only(lints::named_arguments_used_positionally)),
            ("rust-unused-imports".to_owned(), message_only(lints::unused_imports)),
            ("rust-duplicate-underscore-argument".to_owned(), message_only(lints::duplicate_underscore_argument)),
            ("rust-get-first".to_owned(), message_only(GetFirstCheck::boxed)),
            ("rust-for-kv-map".to_owned(), message_only(ForKvMapCheck::boxed)),
            ("rust-len-zero".to_owned(), message_only(LenZeroCheck::boxed)),
            ("rust-map-clone".to_owned(), message_only(MapCloneCheck::boxed)),
            ("rust-multiple-inherent-impl".to_owned(), message_only(lints::multiple_inherent_impl)),
            ("rust-single-use-lifetimes".to_owned(), message_only(lints::single_use_lifetimes)),
            ("rust-unconditional-recursion".to_owned(), message_only(lints::unconditional_recursion)),
            ("rust-undocumented-unsafe-blocks".to_owned(), message_only(lints::undocumented_unsafe_blocks)),
            ("rust-unused-doc-comments".to_owned(), message_only(lints::unused_doc_comments)),
            ("rust-unused-labels".to_owned(), message_only(lints::unused_labels)),
            ("rust-unused-lifetimes".to_owned(), message_only(lints::unused_lifetimes)),
            ("rust-unused-type-parameters".to_owned(), message_only(lints::unused_type_parameters)),
            (
                "rust-redundant-closure".to_owned(),
                message_only(RedundantClosureCheck::boxed),
            ),
        ])
    }
}

/// Every provider a run over Rust files registers: the shared checks, then the Rust ones.
#[must_use]
pub fn rust_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![
        Box::new(CoreCheckProvider),
        Box::new(RustCheckProvider),
        Box::new(taint::rust_taint_provider()),
    ]
}
