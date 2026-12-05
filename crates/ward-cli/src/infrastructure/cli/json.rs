//! The JSON document of `ward check --format json`, schema version 2: the field order and the
//! omitted empty fields of the 0.12.x report.

use crate::domain::gate::{CheckReport, GateResult, OutputVisibility, SeverityThreshold};
use serde_json::{json, Map, Value};

const SCHEMA_VERSION: u32 = 2;
/// Lines of `output` kept per check.
const OUTPUT_TAIL_LINES: usize = 200;

pub fn render(report: &CheckReport, strict: bool, fail_fast: bool, threshold: SeverityThreshold) -> String {
    let mut root = Map::new();
    root.insert("schemaVersion".to_owned(), json!(SCHEMA_VERSION));
    root.insert("status".to_owned(), json!(report.status_name()));
    root.insert("failFast".to_owned(), json!(fail_fast));
    root.insert("severity".to_owned(), json!(threshold.id()));
    root.insert("project".to_owned(), project(report));
    root.insert("checks".to_owned(), Value::Array(report.results.iter().map(|r| check(r, threshold)).collect()));
    root.insert("policies".to_owned(), json!([policy(report, strict)]));
    if !report.partial_paths.is_empty() {
        root.insert("partial".to_owned(), json!({ "paths": report.partial_paths }));
    }
    Value::Object(root).to_string()
}

/// The document printed instead of a report when the check could not run.
pub fn error(message: &str) -> String {
    json!({ "status": "ERROR", "error": message }).to_string()
}

fn project(report: &CheckReport) -> Value {
    let project = &report.project;
    let mut map = Map::new();
    map.insert("language".to_owned(), json!(project.language.name()));
    map.insert("buildTool".to_owned(), json!(project.build_tool.name()));
    map.insert("framework".to_owned(), json!(project.framework.name()));
    map.insert("root".to_owned(), json!(project.root.to_string_lossy()));
    if !project.language_version.is_empty() {
        map.insert("languageVersion".to_owned(), json!(project.language_version));
    }
    Value::Object(map)
}

fn policy(report: &CheckReport, strict: bool) -> Value {
    let message = if report.passed() { "Policy passed." } else { "One or more quality gates failed." };
    json!({ "name": if strict { "strict" } else { "all-gates-pass" }, "passed": report.passed(), "message": message })
}

fn check(result: &GateResult, threshold: SeverityThreshold) -> Value {
    let visibility = OutputVisibility::of(result, threshold);
    let mut map = Map::new();
    map.insert("name".to_owned(), json!(result.name));
    map.insert("type".to_owned(), json!(result.gate_type));
    map.insert("status".to_owned(), json!(result.status.name()));
    map.insert("command".to_owned(), json!(result.command.join(" ")));
    map.insert("exitCode".to_owned(), json!(result.exit_code));
    map.insert("durationMs".to_owned(), json!(u64::try_from(result.duration.as_millis()).unwrap_or(u64::MAX)));
    if visibility == OutputVisibility::Full {
        map.insert("stdout".to_owned(), json!(result.stdout));
        map.insert("stderr".to_owned(), json!(result.stderr));
    }
    let summary = result.summary.clone().unwrap_or_else(|| result.status.name().to_owned());
    map.insert("summary".to_owned(), json!(summary));
    if visibility != OutputVisibility::None {
        let source = if result.stdout.trim().is_empty() { &result.stderr } else { &result.stdout };
        map.insert("output".to_owned(), json!(tail(source)));
    }
    map.insert("findings".to_owned(), json!([]));
    map.insert("findingsTotal".to_owned(), json!(0));
    map.insert("findingsHidden".to_owned(), json!(0));
    map.insert("findingsTruncated".to_owned(), json!(false));
    if let Some(scope) = result.scope {
        map.insert("scope".to_owned(), json!(scope.label()));
    }
    if let Some(prerequisite) = &result.prerequisite {
        let dto = json!({ "kind": "executable", "executable": prerequisite.executable, "remediation": prerequisite.remediation });
        map.insert("prerequisite".to_owned(), dto);
    }
    Value::Object(map)
}

/// The last lines of `text`; shorter text stays as it is.
fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= OUTPUT_TAIL_LINES {
        return text.to_owned();
    }
    lines[lines.len() - OUTPUT_TAIL_LINES..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::gate::{GateScope, GateStatus, Prerequisite};
    use crate::domain::project::{BuildTool, Framework, Language, Project};
    use std::path::PathBuf;

    fn report(results: Vec<GateResult>) -> CheckReport {
        let project = Project { language_version: "3.12".to_owned(), ..Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Uv, Framework::FastApi) };
        CheckReport::new(project, results)
    }

    #[test]
    fn a_passed_gate_shows_no_output_and_the_report_follows_the_schema_order() {
        let json = render(&report(vec![GateResult::new("ok", GateStatus::Passed)]), false, false, SeverityThreshold::Warning);
        assert_eq!(
            json,
            "{\"schemaVersion\":2,\"status\":\"PASSED\",\"failFast\":false,\"severity\":\"warning\",\
             \"project\":{\"language\":\"PYTHON\",\"buildTool\":\"UV\",\"framework\":\"FASTAPI\",\"root\":\"/p\",\"languageVersion\":\"3.12\"},\
             \"checks\":[{\"name\":\"ok\",\"type\":\"ok\",\"status\":\"PASSED\",\"command\":\"\",\"exitCode\":0,\"durationMs\":0,\
             \"summary\":\"PASSED\",\"findings\":[],\"findingsTotal\":0,\"findingsHidden\":0,\"findingsTruncated\":false}],\
             \"policies\":[{\"name\":\"all-gates-pass\",\"passed\":true,\"message\":\"Policy passed.\"}]}"
        );
    }

    #[test]
    fn a_failed_gate_has_output_scope_prerequisite_and_the_strict_policy_name() {
        let failed = GateResult {
            stderr: "boom\n".to_owned(),
            prerequisite: Some(Prerequisite { executable: "t".to_owned(), remediation: "Install t or add it to PATH.".to_owned() }),
            ..GateResult::new("g", GateStatus::Unavailable).with_scope(GateScope::Narrowed)
        };
        let mut report = report(vec![failed]);
        report.partial_paths = vec!["a.py".to_owned()];
        let json = render(&report, true, true, SeverityThreshold::Info);
        assert!(json.contains("\"stdout\":\"\",\"stderr\":\"boom\\n\",\"summary\":\"UNAVAILABLE\",\"output\":\"boom\\n\""), "{json}");
        assert!(json.contains("\"scope\":\"narrowed\",\"prerequisite\":{\"kind\":\"executable\",\"executable\":\"t\""), "{json}");
        assert!(json.contains("\"policies\":[{\"name\":\"strict\",\"passed\":false"));
        assert!(json.ends_with("\"partial\":{\"paths\":[\"a.py\"]}}"));
    }

    #[test]
    fn output_keeps_the_last_two_hundred_lines() {
        let text: String = (1..=250).map(|n| format!("{n}\n")).collect();
        let kept = tail(&text);
        assert!(kept.starts_with("51\n") && kept.ends_with("\n250") && kept.lines().count() == 200);
        assert_eq!(tail("a\n"), "a\n");
    }

    #[test]
    fn an_error_is_a_two_field_document() {
        assert_eq!(error("no \"x\""), "{\"status\":\"ERROR\",\"error\":\"no \\\"x\\\"\"}");
    }
}
