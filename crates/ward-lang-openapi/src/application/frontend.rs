//! The frontend of OpenAPI units: it reads YAML and JSON alike and reports a syntax problem as a
//! diagnostic next to an empty tree. The text, not the extension, decides.

use crate::domain::yaml::{YamlDiagnostic, parse};
use ward_analysis_api::domain::ir::{
    AnalysisFinding, AnalysisSeverity, FindingDetail, SourceUnit,
};
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult};

/// The rule id of every syntax finding.
const RULE_ID: &str = "syntax";

/// Parses the YAML and JSON of OpenAPI documents with [`parse`].
#[derive(Debug, Clone, Copy, Default)]
pub struct OpenApiLanguageFrontend;

impl LanguageFrontend for OpenApiLanguageFrontend {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        let result = parse(unit.text());
        let diagnostics = result
            .diagnostics
            .iter()
            .filter_map(|problem| finding(unit, problem))
            .collect();
        ParseResult {
            tree: result.tree,
            diagnostics,
        }
    }
}

fn finding(unit: &SourceUnit, problem: &YamlDiagnostic) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: RULE_ID.to_owned(),
        severity: AnalysisSeverity::Error,
        message: problem.message.clone(),
    };
    AnalysisFinding::new(
        detail,
        Some(unit.path().to_owned()),
        Some((problem.line, problem.column)),
    )
    .ok()
}
