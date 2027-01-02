//! Given two providers that register the same check name, when the registry is built, then it
//! fails and names the check.
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::application::rule::{
    BuiltCheck, CheckFactory, CheckGroup, CheckProvider, CheckRegistry,
};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

struct Quiet;

impl RuleCheck for Quiet {
    fn matches(&self, _root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        Vec::new()
    }
}

struct Provider(&'static str, Vec<&'static str>);

impl CheckProvider for Provider {
    fn name(&self) -> &str {
        self.0
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        self.1
            .iter()
            .map(|name| {
                let factory = CheckFactory::new(|_| Ok(BuiltCheck::Unit(Box::new(Quiet))));
                ((*name).to_owned(), factory)
            })
            .collect()
    }
}

#[test]
fn two_providers_with_one_check_name_fail_and_name_the_check_and_both_providers() {
    let error = CheckRegistry::new(vec![
        Box::new(Provider("JvmCheckProvider", vec!["lines", "count"])),
        Box::new(Provider("PythonCheckProvider", vec!["lines"])),
    ])
    .err()
    .expect("a duplicate");
    assert_eq!(
        error.to_string(),
        "check 'lines' is registered by both JvmCheckProvider and PythonCheckProvider"
    );
}

#[test]
fn distinct_names_are_found_by_name_and_listed() {
    let registry = CheckRegistry::new(vec![
        Box::new(Provider("A", vec!["lines"])),
        Box::new(Provider("B", vec!["count"])),
    ])
    .expect("no clash");
    assert!(registry.find("lines").is_some());
    assert!(registry.find("missing").is_none());
    assert_eq!(registry.names(), ["count", "lines"]);
}

#[test]
fn one_provider_that_joins_two_maps_with_one_name_fails() {
    let part = |name: &str| {
        let factory = CheckFactory::new(|_| Ok(BuiltCheck::Unit(Box::new(Quiet))));
        BTreeMap::from([(name.to_owned(), factory)])
    };
    let error = CheckRegistry::union(vec![part("a"), part("a")])
        .err()
        .expect("clash");
    assert_eq!(error.to_string(), "check 'a' is registered twice");
    assert_eq!(
        CheckRegistry::union(vec![part("a"), part("b")])
            .expect("joined")
            .len(),
        2
    );
}

/// A provider whose groups each register the names given for them.
struct Grouped(Vec<(&'static str, &'static str)>);

impl CheckProvider for Grouped {
    fn name(&self) -> &str {
        "rust"
    }

    fn checks(&self) -> BTreeMap<String, CheckFactory> {
        CheckGroup::joined(self.groups())
    }

    fn groups(&self) -> Vec<CheckGroup> {
        self.0
            .iter()
            .map(|(group, check)| {
                let factory = CheckFactory::new(|_| Ok(BuiltCheck::Unit(Box::new(Quiet))));
                CheckGroup::new(group, [((*check).to_owned(), factory)])
            })
            .collect()
    }
}

#[test]
fn two_groups_with_one_check_name_fail_and_name_the_check_and_both_groups() {
    let error = CheckRegistry::new(vec![Box::new(Grouped(vec![("docs", "lines"), ("derives", "lines")]))])
        .err()
        .expect("a duplicate");
    assert_eq!(error.to_string(), "check 'lines' is registered by both rust/docs and rust/derives");
}
