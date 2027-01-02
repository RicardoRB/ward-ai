//! The factories that several groups of checks build with.
use crate::domain::lints::{self, Found};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;

pub(super) fn message_only(build: fn(String) -> Box<dyn RuleCheck>) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| Ok(BuiltCheck::Unit(build(body.required("message")?))))
}

/// A check made of the rule's message and one scan of the tree.
pub(super) fn lint(scan: fn(&SyntaxNode) -> Vec<Found>) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| Ok(BuiltCheck::Unit(lints::boxed(body.required("message")?, scan))))
}

/// A [`lint`] whose scan also reads the path of the file.
pub(super) fn lint_by_path(scan: fn(&SyntaxNode, &str) -> Vec<Found>) -> CheckFactory {
    CheckFactory::new(move |body: &RuleBody| Ok(BuiltCheck::Unit(lints::boxed_by_path(body.required("message")?, scan))))
}
