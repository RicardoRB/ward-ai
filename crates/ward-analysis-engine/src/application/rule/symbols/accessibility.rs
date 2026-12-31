//! `ward:swift/redundant-public-accessibility`, as `SwiftModuleAccessibility` finds it: a public or
//! open declaration that only files of its own module spell, so it can be internal. A declaration
//! stays public when the interface of one that stays public needs it, when it may be the witness of
//! a conformance or override a member, when something that spells no Swift name calls it, and when
//! its module is part of a library product, whose users are not in the project. A file with no
//! module is never reported.
use super::interface::Interface;
use crate::domain::rule::RuleDefinition;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{AnalysisFinding, FileSummary, FindingDetail, Symbol};

const RULE_ID: &str = "ward:swift/redundant-public-accessibility";
const SWIFT_SUFFIX: &str = ".swift";
const PUBLIC_KIND_PREFIX: &str = "public:";
const CONFORMANCE_PREFIX: &str = "conformance:";

/// Whether `rule` is the redundant public accessibility rule.
pub(super) fn is_rule(rule: &RuleDefinition) -> bool {
    rule.id() == RULE_ID
}

/// The findings of `rule` over the Swift `summaries`, with the module of each file.
pub(super) fn findings(
    rule: &RuleDefinition,
    summaries: &BTreeMap<String, FileSummary>,
    module_of: &dyn Fn(&str) -> Option<String>,
) -> Vec<AnalysisFinding> {
    let swift: Vec<&FileSummary> = summaries.values().filter(|summary| summary.path.ends_with(SWIFT_SUFFIX)).collect();
    let mut users: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for summary in &swift {
        let spelled: BTreeSet<&str> = summary
            .used_names
            .iter()
            .map(|name| name.strip_prefix(CONFORMANCE_PREFIX).unwrap_or(name))
            // the facts of the interface are no spelled names
            .filter(|name| !name.contains(':'))
            .collect();
        for name in spelled {
            users.entry(name.to_owned()).or_default().push(&summary.path);
        }
    }
    let interface = Interface::of(&swift);
    let outside = |declaring: &str, name: &str| {
        module_of(declaring).is_some_and(|module| {
            users.get(name).into_iter().flatten().any(|path| *path != declaring && module_of(path) != Some(module.clone()))
        })
    };
    let mut candidates = Vec::new();
    for summary in &swift {
        let Some(module) = module_of(&summary.path) else {
            continue;
        };
        if interface.published(&summary.path) {
            continue;
        }
        for symbol in &summary.exports {
            let only_here = symbol.kind.starts_with(PUBLIC_KIND_PREFIX)
                && only_in_module(&summary.path, &module, last_component(&symbol.name), &users, module_of);
            if only_here && !interface.pinned(&summary.path, symbol) {
                candidates.push((summary.path.as_str(), module.clone(), symbol));
            }
        }
    }
    interface
        .internal(candidates, &outside)
        .into_iter()
        .filter_map(|(path, module, symbol)| finding(rule, path, &module, symbol))
        .collect()
}

fn only_in_module(
    declaring: &str,
    module: &str,
    name: &str,
    users: &BTreeMap<String, Vec<&str>>,
    module_of: &dyn Fn(&str) -> Option<String>,
) -> bool {
    let others: Vec<&&str> = users.get(name).into_iter().flatten().filter(|path| **path != declaring).collect();
    !others.is_empty() && others.iter().all(|path| module_of(path).as_deref() == Some(module))
}

pub(super) fn last_component(qualified: &str) -> &str {
    qualified.rsplit('.').next().unwrap_or(qualified)
}

fn finding(rule: &RuleDefinition, path: &str, module: &str, symbol: &Symbol) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: rule.id().to_owned(),
        severity: rule.severity(),
        message: format!("public declaration '{}' is used only within module '{module}'; it can be internal", symbol.name),
    };
    let position = (symbol.span.start_line(), symbol.span.start_column());
    AnalysisFinding::new(detail, Some(path.to_owned()), Some(position)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::rule::RuleCapability;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity, Span};

    fn summary(path: &str, exports: &[(&str, &str)], used: &[&str]) -> (String, FileSummary) {
        let span = Span::new(2, 3, 2, 4, 0, 1).expect("span");
        let exports = exports
            .iter()
            .map(|(name, kind)| Symbol { name: (*name).to_owned(), span, kind: (*kind).to_owned(), detail: String::new() })
            .collect();
        let mut summary = FileSummary::declarations(path, exports, Vec::new(), Vec::new());
        summary.used_names = used.iter().map(|name| (*name).to_owned()).collect();
        (path.to_owned(), summary)
    }

    #[test]
    fn a_public_name_used_only_inside_its_module_is_reported_once_a_module_is_known() {
        let rule = RuleDefinition::new(RULE_ID, [AnalysisLanguage::Swift], RuleCapability::Symbols, AnalysisSeverity::Warning, "")
            .expect("rule");
        let summaries = BTreeMap::from([
            summary("Core/A.swift", &[("Box", "public:type"), ("Shared", "public:type"), ("Box", "")], &[]),
            summary("Core/B.swift", &[], &["Box", "conformance:Shared"]),
            summary("App/C.swift", &[], &["Shared"]),
        ]);
        let modules = |path: &str| path.split('/').next().map(str::to_owned);
        let found = findings(&rule, &summaries, &modules);
        let messages: Vec<String> = found.iter().map(|f| format!("{}:{}", f.file().unwrap_or_default(), f.message())).collect();
        assert_eq!(
            messages,
            ["Core/A.swift:public declaration 'Box' is used only within module 'Core'; it can be internal"]
        );
        assert!(findings(&rule, &summaries, &|_: &str| None).is_empty());
    }
}
