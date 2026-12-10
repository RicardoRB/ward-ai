//! Builds the findings of the rules: a message at the value of a node.
use super::OpenApiFinding;
use crate::domain::document::DocNode;
use std::collections::HashSet;

/// A finding at `node`, where Spectral reports it: its value, which a key never is.
pub(super) fn at(node: &DocNode, message: impl Into<String>) -> OpenApiFinding {
    OpenApiFinding {
        file: node.file.clone(),
        span: node.report_span(),
        message: message.into(),
    }
}

/// The findings without the repeats Spectral drops: the same file, position and message.
pub(super) fn distinct(findings: Vec<OpenApiFinding>) -> Vec<OpenApiFinding> {
    let mut seen = HashSet::new();
    findings
        .into_iter()
        .filter(|finding| seen.insert(finding.clone()))
        .collect()
}
