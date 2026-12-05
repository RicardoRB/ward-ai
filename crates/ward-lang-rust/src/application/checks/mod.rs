//! The declarative checks that only Rust rules use, and the providers a Rust run registers.
pub mod taint;

use crate::domain::typed::{GetFirstCheck, LenZeroCheck, MapCloneCheck, RedundantClosureCheck};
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
            ("rust-get-first".to_owned(), message_only(GetFirstCheck::boxed)),
            ("rust-len-zero".to_owned(), message_only(LenZeroCheck::boxed)),
            ("rust-map-clone".to_owned(), message_only(MapCloneCheck::boxed)),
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
