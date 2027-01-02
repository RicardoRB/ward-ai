//! Rust checks that the shape language cannot state: they compare a name or a line with other parts of the same
//! file. Each one is a function of the syntax tree that lists the places to report.
mod arm_types;
pub(crate) mod arms;
pub(crate) mod array_commas;
pub(crate) mod bindings;
mod condvar;
mod declared_paths;
mod values;
mod exact_arithmetic;
mod float_bounds;
pub(crate) mod branches;
pub(crate) mod derives;
pub(crate) mod doc_lists;
pub(crate) mod doc_markup;
pub(crate) mod doc_sections;
pub(crate) mod doc_tests;
pub(crate) mod docs;
pub(crate) mod evaluation_order;
pub(crate) mod format_args;
pub(crate) mod format_literals;
mod format_placeholders;
pub(crate) mod generics;
pub(crate) mod groupings;
pub(crate) mod impls;
pub(crate) mod labels;
pub(crate) mod macro_commas;
pub(crate) mod masks;
pub(crate) mod module_files;
mod mixed_branches;
pub(crate) mod modules;
mod must_use_returns;
pub(crate) mod numbers;
mod operands;
mod private_iterables;
pub(crate) mod ranges;
pub(crate) mod recursion;
pub(crate) mod recursion_params;
pub(crate) mod redundant_comparisons;
mod returned_references;
mod range_bounds;
mod range_writes;
mod rebinding;
pub(crate) mod shadowing;
mod shape_exemptions;
pub(crate) mod similar_names;
pub(crate) mod single_call;
pub(crate) mod spacing;
pub(crate) mod sql_format;
pub(crate) mod struct_update;
pub(crate) mod structs;
mod trait_names;
pub(crate) mod type_complexity;
mod uninit_types;
pub(crate) mod unsafe_blocks;
mod versions;
pub(crate) mod wakers;

use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// A place a scan reports, and how sure the scan is of it.
pub(crate) struct Found {
    span: Span,
    certainty: Certainty,
}

impl Found {
    pub(crate) const fn sure(span: Span) -> Self {
        Self { span, certainty: Certainty::High }
    }

    pub(crate) const fn unsure(span: Span) -> Self {
        Self { span, certainty: Certainty::Low }
    }
}

/// A check made of one message and one scan of the tree.
struct Scan {
    message: String,
    scan: fn(&SyntaxNode) -> Vec<Found>,
}

impl RuleCheck for Scan {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.scan)(root)
            .into_iter()
            .map(|found| RuleMatch::at(found.span, self.message.clone()).with_certainty(found.certainty))
            .collect()
    }
}

pub(crate) fn boxed(message: String, scan: fn(&SyntaxNode) -> Vec<Found>) -> Box<dyn RuleCheck> {
    Box::new(Scan { message, scan })
}

/// A check made of one message and one scan of the tree that also reads the path of the file.
struct PathScan {
    message: String,
    scan: fn(&SyntaxNode, &str) -> Vec<Found>,
}

impl RuleCheck for PathScan {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.scan)(root, unit.path())
            .into_iter()
            .map(|found| RuleMatch::at(found.span, self.message.clone()).with_certainty(found.certainty))
            .collect()
    }
}

pub(crate) fn boxed_by_path(message: String, scan: fn(&SyntaxNode, &str) -> Vec<Found>) -> Box<dyn RuleCheck> {
    Box::new(PathScan { message, scan })
}

pub use condvar::*;
pub use exact_arithmetic::*;
pub use float_bounds::*;
pub use mixed_branches::*;
pub use must_use_returns::*;
pub use private_iterables::*;
pub use trait_names::*;
pub use returned_references::*;
pub use versions::*;
pub use range_writes::*;
pub use rebinding::*;
pub use shape_exemptions::*;
pub use uninit_types::*;
pub use range_bounds::*;
pub use sql_format::*;
