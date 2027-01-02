//! The C# checks that the shape language cannot state: they compare a declaration with its
//! documentation or with the declarations before it. A rule body names one with
//! `check = "csharp-scan"` and `rule = "<name>"`.

use super::documentation::{Locator, locator};
use super::syntax::TreeScan;
use super::{design, idioms, modern, names, ordering, style, typed};
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// A check made of one message and one locator.
struct Scan {
    message: String,
    certainty: Certainty,
    locate: Locator,
}

impl RuleCheck for Scan {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        (self.locate)(root, unit.path()).into_iter().map(|span| RuleMatch::at(span, self.message.clone()).with_certainty(self.certainty)).collect()
    }
}

fn on_tree(scan: TreeScan) -> Option<Locator> {
    Some(Box::new(move |root, _| scan(root)))
}

/// The rules that read the tree alone, by name: the table of each module that holds scans.
fn tree_scans() -> impl Iterator<Item = (&'static str, TreeScan)> {
    [ordering::SCANS, modern::SCANS, design::SCANS, names::SCANS, style::SCANS]
        .into_iter()
        .chain(typed::SCAN_GROUPS.iter().copied())
        .chain(idioms::SCAN_GROUPS.iter().copied())
        .flatten()
        .copied()
}

/// The locator of the rule called `name`, or `None` when the module has no such rule.
fn named(name: &str) -> Option<Locator> {
    if let Some((_, scan)) = tree_scans().find(|(rule, _)| *rule == name) {
        return on_tree(scan);
    }
    // The header rule of another category reuses the documentation locator.
    locator(if name == "file-header-missing" { "file-header-required" } else { name })
}

/// The check of the rule called `name`, reporting `message`.
#[must_use]
pub fn scan(name: &str, message: String, certainty: Certainty) -> Option<Box<dyn RuleCheck>> {
    named(name).map(|locate| Box::new(Scan { message, certainty, locate }) as Box<dyn RuleCheck>)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_modules_hold_a_scan_of_one_rule() {
        let mut names: Vec<&str> = tree_scans().map(|(name, _)| name).collect();
        names.sort_unstable();
        let twice: Vec<&&str> = names.windows(2).filter(|pair| pair[0] == pair[1]).map(|pair| &pair[0]).collect();
        assert!(twice.is_empty(), "{twice:?}");
    }
}
