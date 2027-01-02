//! The checks a run over C# files registers: the shared checks, the `csharp-scan` check for the
//! rules that compare a declaration with its documentation or with the declarations before it,
//! and the taint check over the bundled C# specifications. `forbidden-node` is the declarative
//! matcher's own.
//! Each group of checks is a module that names its checks; the provider only joins the groups.

mod newer_form;
mod project;
mod scan;
mod sizes;
pub mod taint;
mod typed;
mod unless;

use crate::domain::newer::ConditionalCode;
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_engine::application::rule::{CheckFactory, CheckGroup, CheckProvider, CoreCheckProvider};

/// The checks of the C# module.
#[derive(Clone)]
pub struct CSharpCheckProvider {
    /// What the rules that propose a newer form read of `#if` directives.
    code: Arc<dyn ConditionalCode>,
}

impl CheckProvider for CSharpCheckProvider {
    fn name(&self) -> &str {
        "csharp"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        CheckGroup::joined(self.groups())
    }

    fn groups(&self) -> Vec<CheckGroup> {
        vec![
            CheckGroup::new("newer_form", newer_form::checks(Arc::clone(&self.code))),
            CheckGroup::new("project", project::checks()),
            CheckGroup::new("scan", scan::checks()),
            CheckGroup::new("sizes", sizes::checks()),
            CheckGroup::new("typed", typed::checks()),
            CheckGroup::new("unless", unless::checks()),
        ]
    }
}

/// Every provider a run over C# files registers: the shared checks, the C# ones, then the C#
/// taint check. `code` reads the conditional compilation of a file.
#[must_use]
pub fn csharp_providers(code: Arc<dyn ConditionalCode>) -> Vec<Box<dyn CheckProvider>> {
    vec![
        Box::new(CoreCheckProvider),
        Box::new(CSharpCheckProvider { code }),
        Box::new(taint::csharp_taint_provider()),
    ]
}
