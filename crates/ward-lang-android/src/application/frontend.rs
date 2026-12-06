//! The frontend of Android units: it reads the manifest and resource XML with
//! [`parse`](crate::domain::xml::parse) and reports a syntax problem as a diagnostic next to an
//! empty tree.
use crate::domain::xml::{XmlDiagnostic, parse};
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisSeverity, FindingDetail, SourceUnit};
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult};

const RULE_ID: &str = "syntax";

/// Parses the XML of Android manifests and resources.
#[derive(Debug, Clone, Copy, Default)]
pub struct AndroidXmlFrontend;

impl LanguageFrontend for AndroidXmlFrontend {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        let result = parse(unit.text());
        ParseResult {
            tree: result.tree,
            diagnostics: result.diagnostics.iter().filter_map(|problem| finding(unit, problem)).collect(),
        }
    }
}

fn finding(unit: &SourceUnit, problem: &XmlDiagnostic) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: RULE_ID.to_owned(),
        severity: AnalysisSeverity::Error,
        message: problem.message.clone(),
    };
    AnalysisFinding::new(detail, Some(unit.path().to_owned()), Some((problem.line, problem.column))).ok()
}
