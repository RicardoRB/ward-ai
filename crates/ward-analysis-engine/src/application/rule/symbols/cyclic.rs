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
            !edge.reference.deferred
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::rule::RuleCapability;
    use ward_analysis_api::domain::ir::{AnalysisSeverity, Reference, Span};

    const RULE_ID: &str = "ward:python/cyclic-import";

    fn rule() -> RuleDefinition {
        RuleDefinition::new(RULE_ID, [AnalysisLanguage::Python], RuleCapability::Symbols, AnalysisSeverity::Warning, "")
            .expect("rule")
    }

    fn edge(from: &str, to: &str, deferred: bool) -> DependencyEdge {
        let span = Span::new(1, 1, 1, 2, 0, 1).expect("span");
        DependencyEdge {
            from: from.to_owned(),
            to: to.to_owned(),
            reference: Reference { specifier: to.to_owned(), span, deferred },
        }
    }

    fn ring(deferred_edge: Option<usize>) -> Vec<DependencyEdge> {
        let files = ["pkg/a.py", "pkg/b.py", "pkg/c.py"];
        (0..files.len()).map(|i| edge(files[i], files[(i + 1) % files.len()], deferred_edge == Some(i))).collect()
    }

    #[test]
    fn a_ring_of_runtime_imports_is_reported_once_with_its_modules() {
        let found = findings(&rule(), &ring(None));
        assert_eq!(found.len(), 1);
        assert!(found[0].message().starts_with("Cyclic import ("));
        assert!(found[0].message().contains("pkg.a"));
        assert_eq!(found[0].message().matches(" -> ").count(), 2, "the ring names each file once");
        assert!(found[0].file().is_some_and(|file| file.ends_with(PYTHON_SUFFIX)));
    }

    #[test]
    fn a_ring_with_a_deferred_import_is_not_reported() {
        assert!(findings(&rule(), &ring(Some(1))).is_empty());
    }

    #[test]
    fn a_ring_through_a_file_that_is_not_python_is_not_reported() {
        let edges = vec![edge("a.py", "b.js", false), edge("b.js", "a.py", false)];
        assert!(findings(&rule(), &edges).is_empty());
    }
}
