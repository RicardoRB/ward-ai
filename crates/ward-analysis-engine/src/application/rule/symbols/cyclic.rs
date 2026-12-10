//! The import-cycle rule of Python: a cycle among the files of the runtime import graph.

use crate::domain::graph::find_cycles;
use crate::domain::rule::RuleDefinition;
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisLanguage, DependencyEdge, FindingDetail,
};

const PYTHON_SUFFIX: &str = ".py";

/// Whether `rule` is the import-cycle rule of Python.
pub(super) fn is_rule(rule: &RuleDefinition) -> bool {
    rule.id() == "ward:python/cyclic-import" && rule.covers(AnalysisLanguage::Python)
}

/// One finding per cycle of Python files, at the first import of the ring.
pub(super) fn findings(rule: &RuleDefinition, edges: &[DependencyEdge]) -> Vec<AnalysisFinding> {
    let runtime: Vec<DependencyEdge> = edges
        .iter()
        .filter(|edge| {
            !edge.reference.type_checking
                && edge.from.ends_with(PYTHON_SUFFIX)
                && edge.to.ends_with(PYTHON_SUFFIX)
        })
        .cloned()
        .collect();
    find_cycles(&runtime, |path| Some(path.to_owned()))
        .iter()
        .filter_map(|cycle| {
            let first = cycle.edges.first()?;
            let modules: Vec<String> = cycle.slices[..cycle.slices.len() - 1]
                .iter()
                .map(|path| label(path))
                .collect();
            let detail = FindingDetail {
                rule_id: rule.id().to_owned(),
                severity: rule.severity(),
                message: format!("Cyclic import ({})", modules.join(" -> ")),
            };
            let span = first.reference.span;
            AnalysisFinding::new(
                detail,
                Some(first.from.clone()),
                Some((span.start_line(), span.start_column())),
            )
            .ok()
        })
        .collect()
}

fn label(path: &str) -> String {
    path.strip_suffix(PYTHON_SUFFIX)
        .unwrap_or(path)
        .replace('/', ".")
}
