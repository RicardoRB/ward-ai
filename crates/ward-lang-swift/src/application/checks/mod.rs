//! The declarative checks that only Swift rules use, and the providers a Swift run registers.
//! Each group of checks is a module that names its checks; the provider only joins the groups.
mod comments;
mod concurrency;
mod declarations;
mod expressions;
mod factories;
mod files;
mod layout;
mod metrics;
mod receivers;
mod scopes;
mod security;
mod testing;
pub mod taint;

use crate::domain::checks::commented_out_code::ParseFragment;
use std::collections::BTreeMap;
use ward_analysis_engine::application::rule::{CheckFactory, CheckGroup, CheckProvider, CoreCheckProvider};

/// The checks of the Swift module; `parse` reads the code that a comment may hold.
#[derive(Debug, Clone, Copy)]
pub struct SwiftCheckProvider {
    parse: ParseFragment,
}

impl CheckProvider for SwiftCheckProvider {
    fn name(&self) -> &str {
        "swift"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        CheckGroup::joined(self.groups())
    }

    fn groups(&self) -> Vec<CheckGroup> {
        vec![
            CheckGroup::new("comments", comments::checks(self.parse)),
            CheckGroup::new("concurrency", concurrency::checks()),
            CheckGroup::new("declarations", declarations::checks()),
            CheckGroup::new("expressions", expressions::checks()),
            CheckGroup::new("files", files::checks()),
            CheckGroup::new("layout", layout::checks()),
            CheckGroup::new("metrics", metrics::checks()),
            CheckGroup::new("receivers", receivers::checks()),
            CheckGroup::new("scopes", scopes::checks()),
            CheckGroup::new("security", security::checks()),
            CheckGroup::new("testing", testing::checks()),
        ]
    }
}

/// Every provider a run over Swift files registers: the shared checks, then the Swift ones.
#[must_use]
pub fn swift_providers(parse: ParseFragment) -> Vec<Box<dyn CheckProvider>> {
    vec![Box::new(CoreCheckProvider), Box::new(SwiftCheckProvider { parse }), Box::new(taint::swift_taint_provider())]
}
