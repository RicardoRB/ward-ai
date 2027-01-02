//! The groups of the Android checks.
mod content;
mod literals;
mod manifest;
mod unused;

use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, CheckGroup, RuleBody};
use ward_analysis_engine::domain::check::RuleCheck;

fn unit(build: fn(&RuleBody) -> Box<dyn RuleCheck>) -> CheckFactory {
    CheckFactory::new(move |body| Ok(BuiltCheck::Unit(build(body))))
}

pub(super) fn groups() -> Vec<CheckGroup> {
    vec![
        CheckGroup::new("content", content::checks()),
        CheckGroup::new("literals", literals::checks()),
        CheckGroup::new("manifest", manifest::checks()),
        CheckGroup::new("unused", unused::checks()),
    ]
}
