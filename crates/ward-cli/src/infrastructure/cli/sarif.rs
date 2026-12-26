//! The SARIF 2.1.0 log of `ward check --format sarif`: one run per executed gate, in the field
//! order and with the omitted empty fields of the 0.12.x report.

use crate::domain::finding::{Certainty, Finding, FindingStep};
use crate::domain::gate::{CheckReport, GateResult, GateStatus};
use crate::domain::finding::SeverityThreshold;
use serde_json::{json, Map, Value};

const SCHEMA: &str = "https://json.schemastore.org/sarif-2.1.0.json";
const VERSION: &str = "2.1.0";

pub fn render(report: &CheckReport, threshold: SeverityThreshold) -> String {
    let runs: Vec<Value> = report.results.iter().filter(|result| result.status != GateStatus::Skipped).map(|result| run(result, threshold)).collect();
    let mut root = Map::new();
    root.insert("$schema".to_owned(), json!(SCHEMA));
    root.insert("version".to_owned(), json!(VERSION));
    root.insert("runs".to_owned(), Value::Array(runs));
    Value::Object(root).to_string()
}

/// The SARIF tool name of a gate: `compile` is javac, any other gate its own name.
fn tool_name(result: &GateResult) -> &str {
    if result.name == "compile" { "javac" } else { &result.name }
}

fn run(result: &GateResult, threshold: SeverityThreshold) -> Value {
    let visible = result.visible_findings(threshold);
    let mut rules: Vec<(String, Option<String>)> = Vec::new();
    for finding in visible.items.iter().chain(&visible.low) {
        if rules.iter().all(|(id, _)| *id != finding.rule_id) {
            rules.push((finding.rule_id.clone(), finding.help_uri.clone()));
        }
    }
    let mut results: Vec<Value> = visible.items.iter().chain(&visible.low).map(|finding| result_json(finding)).collect();
    if !result.passed() && visible.items.is_empty() && result.prerequisite.is_none() {
        rules.push((result.name.clone(), None));
        let text = format!("Quality gate '{}' did not pass (status {}).", result.name, result.status.name());
        results.push(json!({ "ruleId": result.name, "level": "error", "message": { "text": text }, "locations": [] }));
    }
    let rule_values: Vec<Value> = rules.iter().map(|(id, uri)| rule(id, uri.as_deref())).collect();
    let mut map = Map::new();
    map.insert("tool".to_owned(), json!({ "driver": { "name": tool_name(result), "rules": rule_values } }));
    map.insert("results".to_owned(), Value::Array(results));
    let properties = json!({
        "gate": result.name,
        "status": result.status.name(),
        "findingsTotal": visible.total,
        "findingsHidden": visible.hidden,
        "findingsTruncated": visible.truncated,
    });
    map.insert("properties".to_owned(), properties);
    if result.prerequisite.is_some() {
        let note = json!({ "level": "error", "message": { "text": result.summary } });
        map.insert("invocations".to_owned(), json!([{ "executionSuccessful": false, "toolExecutionNotifications": [note] }]));
    }
    Value::Object(map)
}

fn rule(id: &str, help_uri: Option<&str>) -> Value {
    let mut map = Map::new();
    map.insert("id".to_owned(), json!(id));
    if let Some(uri) = help_uri {
        map.insert("helpUri".to_owned(), json!(uri));
    }
    Value::Object(map)
}

fn result_json(finding: &Finding) -> Value {
    let mut map = Map::new();
    map.insert("ruleId".to_owned(), json!(finding.rule_id));
    map.insert("level".to_owned(), json!(finding.severity.label()));
    map.insert("message".to_owned(), json!({ "text": finding.message }));
    map.insert("locations".to_owned(), Value::Array(location(finding).into_iter().collect()));
    if !finding.path.is_empty() {
        let steps: Vec<Value> = finding.path.iter().map(step).collect();
        map.insert("codeFlows".to_owned(), json!([{ "threadFlows": [{ "locations": steps }] }]));
    }
    let mut properties = Map::new();
    if finding.certainty == Certainty::Low {
        properties.insert("confidence".to_owned(), json!(finding.certainty.key()));
    }
    if let Some(flow) = &finding.flow_confidence {
        properties.insert("flowConfidence".to_owned(), json!(flow));
        if !finding.assumptions.is_empty() {
            properties.insert("assumptions".to_owned(), json!(finding.assumptions));
        }
    }
    if !properties.is_empty() {
        map.insert("properties".to_owned(), Value::Object(properties));
    }
    Value::Object(map)
}

fn location(finding: &Finding) -> Option<Value> {
    let file = finding.file.as_ref()?;
    let mut physical = Map::new();
    physical.insert("artifactLocation".to_owned(), json!({ "uri": uri(file) }));
    if let Some(line) = finding.line {
        let mut region = Map::new();
        region.insert("startLine".to_owned(), json!(line));
        if let Some(column) = finding.column {
            region.insert("startColumn".to_owned(), json!(column));
        }
        physical.insert("region".to_owned(), Value::Object(region));
    }
    Some(json!({ "physicalLocation": Value::Object(physical) }))
}

fn step(step: &FindingStep) -> Value {
    let region = json!({ "startLine": step.line, "startColumn": step.column });
    let physical = json!({ "artifactLocation": { "uri": uri(&step.file) }, "region": region });
    json!({ "physicalLocation": physical, "message": { "text": step.message } })
}

/// A path outside the project is a file URI; any other stays repository-relative.
fn uri(file: &str) -> String {
    if file.starts_with('/') { format!("file://{file}") } else { file.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::finding::{FindingSeverity, GateFindings};
    use crate::domain::gate::Prerequisite;
    use crate::domain::project::{BuildTool, Framework, Language, Project};
    use std::path::PathBuf;

    fn finding(file: Option<&str>, line: Option<u32>) -> Finding {
        Finding {
            tool: "ward".to_owned(),
            rule_id: "ward:python/x".to_owned(),
            severity: FindingSeverity::Warning,
            message: "m".to_owned(),
            file: file.map(str::to_owned),
            line,
            column: line.map(|_| 4),
            help_uri: Some("https://help".to_owned()),
            path: Vec::new(),
            flow_confidence: None, certainty: Certainty::High, test_code: false,
            assumptions: Vec::new(),
        }
    }

    fn log(results: Vec<GateResult>) -> Value {
        let project = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None);
        serde_json::from_str(&render(&CheckReport::new(project, results), SeverityThreshold::Info)).expect("json")
    }

    #[test]
    fn a_finding_has_a_location_a_rule_with_its_help_and_a_flow_with_its_confidence() {
        let mut flow = finding(Some("/abs/a.py"), Some(3));
        flow.path = vec![FindingStep { file: "b.py".to_owned(), line: 1, column: 2, message: "source".to_owned() }];
        flow.flow_confidence = Some("possible".to_owned());
        flow.assumptions = vec!["assumed".to_owned()];
        let gate = GateResult { findings: GateFindings::of(vec![flow, finding(None, None), finding(Some("c.py"), None)]), ..GateResult::new("compile", GateStatus::Failed) };
        let run = &log(vec![gate])["runs"][0];
        assert_eq!(run["tool"]["driver"]["name"], "javac");
        assert_eq!(run["tool"]["driver"]["rules"], json!([{ "id": "ward:python/x", "helpUri": "https://help" }]));
        let results = &run["results"];
        assert_eq!(results[0]["locations"][0]["physicalLocation"]["artifactLocation"]["uri"], "file:///abs/a.py");
        assert_eq!(results[0]["locations"][0]["physicalLocation"]["region"], json!({ "startLine": 3, "startColumn": 4 }));
        assert_eq!(results[0]["codeFlows"][0]["threadFlows"][0]["locations"][0]["message"]["text"], "source");
        assert_eq!(results[0]["properties"], json!({ "flowConfidence": "possible", "assumptions": ["assumed"] }));
        assert_eq!(results[1]["locations"], json!([]));
        assert!(results[2]["locations"][0]["physicalLocation"].get("region").is_none());
    }

    #[test]
    fn a_failed_gate_without_findings_is_one_gate_level_result_and_a_skipped_gate_has_no_run() {
        let failed = GateResult::new("lint", GateStatus::Failed);
        let skipped = GateResult::new("off", GateStatus::Skipped);
        let runs = &log(vec![failed, skipped])["runs"];
        assert_eq!(runs.as_array().map(Vec::len), Some(1));
        assert_eq!(runs[0]["results"][0]["message"]["text"], "Quality gate 'lint' did not pass (status FAILED).");
        assert_eq!(runs[0]["properties"]["status"], "FAILED");
    }

    #[test]
    fn a_gate_that_cannot_start_is_a_failed_invocation_not_a_result() {
        let prerequisite = Prerequisite { executable: "x".to_owned(), remediation: "Install x.".to_owned() };
        let gate = GateResult { summary: Some("needs x".to_owned()), prerequisite: Some(prerequisite), ..GateResult::new("lint", GateStatus::Unavailable) };
        let run = &log(vec![gate])["runs"][0];
        assert_eq!(run["results"], json!([]));
        assert_eq!(run["invocations"][0]["toolExecutionNotifications"][0]["message"]["text"], "needs x");
    }
}
