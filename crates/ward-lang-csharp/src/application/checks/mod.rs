//! The checks a run over C# files registers. The C# rules use only shared checks (`count`,
//! `identifier-pattern`, `text-pattern`, `duplicate-code`) and the taint check over the bundled
//! C# specifications; `forbidden-node` is the declarative matcher's own.

pub mod taint;

use ward_analysis_engine::application::rule::{CheckProvider, CoreCheckProvider};

/// Every provider a run over C# files registers: the shared checks, then the C# taint check.
#[must_use]
pub fn csharp_providers() -> Vec<Box<dyn CheckProvider>> {
    vec![
        Box::new(CoreCheckProvider),
        Box::new(taint::csharp_taint_provider()),
    ]
}
