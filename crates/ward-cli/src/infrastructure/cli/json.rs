//! The JSON document of `ward check --format json`, schema version 2: the field order and the
//! omitted empty fields of the 0.12.x report.

use crate::domain::finding::{Certainty, Finding, FindingStep, SuppressedFinding};
use crate::domain::gate::{CheckReport, FileCounts, GateResult, OutputVisibility, SkippedFile};
use crate::domain::oversize::MAX_FILE_BYTES;
use crate::domain::finding::SeverityThreshold;
use crate::domain::learning::LearningOutcome;
use serde_json::{json, Map, Value};
use std::io::{self, Write};

const SCHEMA_VERSION: u32 = 2;
/// Lines of `output` kept per check.
const OUTPUT_TAIL_LINES: usize = 200;

/// The report; `learning` adds the repeated failures and the `--learn-after` count that found them.
pub fn render(report: &CheckReport, strict: bool, fail_fast: bool, threshold: SeverityThreshold, learning: Option<(&LearningOutcome, u32)>) -> String {
    let mut bytes = Vec::new();
    // Writing to a vector fails only when serialization does, which these values never do.
    write(&mut bytes, report, (strict, fail_fast, threshold), learning).unwrap_or_default();
    String::from_utf8(bytes).unwrap_or_default()
}

/// Writes the report of [`render`] to `out` as it is built, one finding at a time, so the
/// document of a large run is never held whole in memory (#1300). `options` are the strict policy
/// flag, the fail-fast flag and the threshold.
pub fn write(out: &mut dyn Write, report: &CheckReport, options: (bool, bool, SeverityThreshold), learning: Option<(&LearningOutcome, u32)>) -> io::Result<()> {
    let (strict, fail_fast, threshold) = options;
    let mut head = Map::new();
    head.insert("schemaVersion".to_owned(), json!(SCHEMA_VERSION));
    head.insert("status".to_owned(), json!(report.status_name()));
    head.insert("failFast".to_owned(), json!(fail_fast));
    head.insert("severity".to_owned(), json!(threshold.id()));
    head.insert("project".to_owned(), project(report));
    let mut tail = Map::new();
    tail.insert("policies".to_owned(), json!([policy(report, strict)]));
    if let Some((outcome, threshold)) = learning {
        let prompts: Vec<Value> = outcome.prompts.iter().map(|prompt| json!({ "key": prompt.key, "gate": prompt.gate, "occurrences": prompt.occurrences, "summary": prompt.summary, "instruction": prompt.instruction() })).collect();
        tail.insert("learning".to_owned(), json!({ "threshold": threshold, "prompts": prompts }));
    }
    if !report.partial_paths.is_empty() {
        tail.insert("partial".to_owned(), json!({ "paths": report.partial_paths }));
    }
    object(out, (&head, &tail), "checks", |out| {
        array(out, report.results.iter(), |out, result| {
            let parts = check(result, threshold);
            object(out, (&parts.head, &parts.tail), "findings", |out| array(out, parts.findings.into_iter(), |out, finding| value(out, &finding_json(finding))))
        })
    })
}

/// A check's fields before and after its findings, and the findings it lists.
struct CheckParts<'a> {
    head: Map<String, Value>,
    findings: Vec<&'a Finding>,
    tail: Map<String, Value>,
}

/// Writes an object of the entries of `fields.0`, then `key` with what `inner` writes, then the
/// entries of `fields.1`: the compact text of a [`Map`] with `key` between them.
fn object(out: &mut dyn Write, fields: (&Map<String, Value>, &Map<String, Value>), key: &str, inner: impl FnOnce(&mut dyn Write) -> io::Result<()>) -> io::Result<()> {
    let (head, tail) = fields;
    out.write_all(b"{")?;
    for (index, (name, item)) in head.iter().enumerate() {
        entry(out, index == 0, name)?;
        value(out, item)?;
    }
    entry(out, head.is_empty(), key)?;
    inner(out)?;
    for (name, item) in tail {
        entry(out, false, name)?;
        value(out, item)?;
    }
    out.write_all(b"}")
}

/// Writes an array of what `each` writes for every item.
fn array<T>(out: &mut dyn Write, items: impl Iterator<Item = T>, mut each: impl FnMut(&mut dyn Write, T) -> io::Result<()>) -> io::Result<()> {
    out.write_all(b"[")?;
    for (index, item) in items.enumerate() {
        if index > 0 {
            out.write_all(b",")?;
        }
        each(out, item)?;
    }
    out.write_all(b"]")
}

/// Writes the name of an entry, after a comma unless it is the `first`.
fn entry(out: &mut dyn Write, first: bool, name: &str) -> io::Result<()> {
    if !first {
        out.write_all(b",")?;
    }
    serde_json::to_writer(&mut *out, name).map_err(io::Error::from)?;
    out.write_all(b":")
}

fn value(out: &mut dyn Write, item: &Value) -> io::Result<()> {
    serde_json::to_writer(out, item).map_err(io::Error::from)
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

/// A check: its fields, with its findings written one at a time.
fn check(result: &GateResult, threshold: SeverityThreshold) -> CheckParts<'_> {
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
    if matches!(visibility, OutputVisibility::Tail | OutputVisibility::Full) {
        let source = if result.stdout.trim().is_empty() { &result.stderr } else { &result.stdout };
        map.insert("output".to_owned(), json!(tail(source)));
    }
    if let Some(errors) = result.errors {
        map.insert("errors".to_owned(), json!(errors));
    }
    if let Some(warnings) = result.warnings {
        map.insert("warnings".to_owned(), json!(warnings));
    }
    let visible = result.visible_findings(threshold);
    let head = std::mem::take(&mut map);
    map.insert("findingsTotal".to_owned(), json!(visible.total));
    map.insert("findingsHidden".to_owned(), json!(visible.hidden));
    map.insert("findingsTruncated".to_owned(), json!(visible.truncated));
    if !result.rules.is_empty() {
        let rules: Vec<Value> = result.rules.iter().map(|rule| json!({ "rule": rule.rule, "category": rule.category, "count": rule.count })).collect();
        map.insert("ruleSummary".to_owned(), Value::Array(rules));
    }
    if let Some(files) = result.files {
        map.insert("files".to_owned(), files_json(files, &result.skipped_files));
    }
    if result.project_rules_not_run > 0 {
        map.insert("projectRulesNotRun".to_owned(), json!(result.project_rules_not_run));
    }
    map.insert("findingsLow".to_owned(), json!(visible.low.len()));
    if !result.skipped_files.is_empty() {
        let skipped: Vec<Value> = result.skipped_files.iter().map(skipped_json).collect();
        map.insert("skippedFiles".to_owned(), Value::Array(skipped));
    }
    if !result.suppressed.is_empty() {
        let suppressed: Vec<Value> = result.suppressed.iter().map(suppressed_json).collect();
        map.insert("suppressedByProject".to_owned(), Value::Array(suppressed));
    }
    if let Some(scope) = result.scope {
        map.insert("scope".to_owned(), json!(scope.label()));
    }
    if let Some(prerequisite) = &result.prerequisite {
        let dto = json!({ "kind": "executable", "executable": prerequisite.executable, "remediation": prerequisite.remediation });
        map.insert("prerequisite".to_owned(), dto);
    }
    let findings = visible.items.into_iter().chain(visible.low).collect();
    CheckParts { head, findings, tail: map }
}

/// The files of a run: how many were analysed, read from the cache and skipped, and the skipped
/// ones by reason.
fn files_json(files: FileCounts, skipped: &[SkippedFile]) -> Value {
    let mut by_reason = Map::new();
    for file in skipped {
        let count = by_reason.get(file.reason).and_then(Value::as_u64).unwrap_or(0);
        by_reason.insert(file.reason.to_owned(), json!(count + 1));
    }
    json!({ "analysed": files.analysed, "fromCache": files.from_cache, "skipped": skipped.len(), "skippedByReason": by_reason })
}

/// A file the gate did not analyse: its path and reason, and for a file over the size or work limit
/// its size (for the size limit) and the limit.
fn skipped_json(file: &SkippedFile) -> Value {
    match (file.bytes, file.nodes_limit) {
        (Some(bytes), _) => json!({ "file": file.path, "reason": file.reason, "bytes": bytes, "limit": MAX_FILE_BYTES }),
        (None, Some(limit)) => json!({ "file": file.path, "reason": file.reason, "limit": limit }),
        (None, None) => json!({ "file": file.path, "reason": file.reason }),
    }
}

fn finding_json(finding: &Finding) -> Value {
    let mut map = Map::new();
    map.insert("tool".to_owned(), json!(finding.tool));
    map.insert("rule".to_owned(), json!(finding.rule_id));
    map.insert("severity".to_owned(), json!(finding.severity.label()));
    map.insert("certainty".to_owned(), json!(finding.certainty.key()));
    map.insert("message".to_owned(), json!(finding.message));
    for (key, value) in [("file", finding.file.as_ref().map(|f| json!(f))), ("line", finding.line.map(|l| json!(l))), ("column", finding.column.map(|c| json!(c))), ("helpUri", finding.help_uri.as_ref().map(|u| json!(u)))] {
        if let Some(value) = value {
            map.insert(key.to_owned(), value);
        }
    }
    if !finding.path.is_empty() {
        map.insert("path".to_owned(), Value::Array(finding.path.iter().map(step_json).collect()));
    }
    if finding.certainty == Certainty::Low {
        map.insert("confidence".to_owned(), json!(finding.certainty.key()));
    }
    if let Some(flow) = &finding.flow_confidence {
        map.insert("flowConfidence".to_owned(), json!(flow));
    }
    if !finding.assumptions.is_empty() {
        map.insert("assumptions".to_owned(), json!(finding.assumptions));
    }
    map.insert("scope".to_owned(), json!(finding.scope().label()));
    Value::Object(map)
}

/// A finding the project suppressed, with the suppression that did it and its reason when it gives one.
fn suppressed_json(suppressed: &SuppressedFinding) -> Value {
    let Value::Object(mut map) = finding_json(&suppressed.finding) else { return Value::Null };
    map.insert("suppressedBy".to_owned(), json!(suppressed.by));
    if let Some(reason) = &suppressed.reason {
        map.insert("reason".to_owned(), json!(reason));
    }
    Value::Object(map)
}

fn step_json(step: &FindingStep) -> Value {
    json!({ "file": step.file, "line": step.line, "column": step.column, "message": step.message })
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
    fn learning_follows_the_policies_with_its_threshold() {
        let prompt = crate::domain::learning::LearningPrompt { key: "k".to_owned(), gate: "g".to_owned(), rule: "r".to_owned(), occurrences: 2, summary: "s".to_owned() };
        let outcome = LearningOutcome { prompts: vec![prompt.clone()], ..LearningOutcome::default() };
        let json = render(&report(vec![GateResult::new("ok", GateStatus::Passed)]), false, false, SeverityThreshold::Warning, Some((&outcome, 2)));
        let expected = format!("\"learning\":{{\"threshold\":2,\"prompts\":[{{\"key\":\"k\",\"gate\":\"g\",\"occurrences\":2,\"summary\":\"s\",\"instruction\":{}}}]}}}}", serde_json::to_string(&prompt.instruction()).unwrap_or_default());
        assert!(json.ends_with(&expected), "{json}");
    }

    #[test]
    fn a_passed_gate_shows_no_output_and_the_report_follows_the_schema_order() {
        let json = render(&report(vec![GateResult::new("ok", GateStatus::Passed)]), false, false, SeverityThreshold::Warning, None);
        assert_eq!(
            json,
            "{\"schemaVersion\":2,\"status\":\"PASSED\",\"failFast\":false,\"severity\":\"warning\",\
             \"project\":{\"language\":\"PYTHON\",\"buildTool\":\"UV\",\"framework\":\"FASTAPI\",\"root\":\"/p\",\"languageVersion\":\"3.12\"},\
             \"checks\":[{\"name\":\"ok\",\"type\":\"ok\",\"status\":\"PASSED\",\"command\":\"\",\"exitCode\":0,\"durationMs\":0,\
             \"summary\":\"PASSED\",\"findings\":[],\"findingsTotal\":0,\"findingsHidden\":0,\"findingsTruncated\":false,\"findingsLow\":0}],\
             \"policies\":[{\"name\":\"all-gates-pass\",\"passed\":true,\"message\":\"Policy passed.\"}]}"
        );
    }

    #[test]
    fn a_file_over_the_work_limit_is_listed_with_the_limit() {
        let skipped = vec![crate::domain::gate::SkippedFile::too_complex("Dense.py", 1_000_000)];
        let passed = GateResult { skipped_files: skipped, files: Some(FileCounts { analysed: 1, from_cache: 0 }), ..GateResult::new("ward", GateStatus::Passed) };
        let json = render(&report(vec![passed]), false, false, SeverityThreshold::Warning, None);
        assert!(json.contains("\"skippedByReason\":{\"too-complex\":1}},\"findingsLow\":0,\"skippedFiles\":[{\"file\":\"Dense.py\",\"reason\":\"too-complex\",\"limit\":1000000}]"), "{json}");
    }

    #[test]
    fn the_files_a_gate_skipped_are_listed_with_their_reason() {
        let skipped = vec![crate::domain::gate::SkippedFile::minified("dist/app.min.js"), crate::domain::gate::SkippedFile::too_large("Big.java", 5_000_000)];
        let files = Some(FileCounts { analysed: 3, from_cache: 4 });
        let passed = GateResult { skipped_files: skipped, files, ..GateResult::new("ward", GateStatus::Passed) };
        let json = render(&report(vec![passed]), false, false, SeverityThreshold::Warning, None);
        assert!(json.contains("\"findingsTruncated\":false,\"files\":{\"analysed\":3,\"fromCache\":4,\"skipped\":2,\"skippedByReason\":{\"minified\":1,\"too-large\":1}},\"findingsLow\":0,\"skippedFiles\":[{\"file\":\"dist/app.min.js\",\"reason\":\"minified\"},{\"file\":\"Big.java\",\"reason\":\"too-large\",\"bytes\":5000000,\"limit\":1048576}]}"), "{json}");
    }

    #[test]
    fn the_findings_the_project_suppressed_are_listed_apart_with_their_reason() {
        let finding = Finding { tool: "ward".to_owned(), rule_id: "ward:javascript/no-eval".to_owned(), severity: crate::domain::finding::FindingSeverity::Error, message: "m".to_owned(), file: Some("src/a.js".to_owned()), line: Some(3), column: None, help_uri: None, path: Vec::new(), flow_confidence: None, assumptions: Vec::new(), certainty: Certainty::High, test_code: false };
        let suppressed = vec![SuppressedFinding { finding: finding.clone(), by: "eslint-disable-next-line".to_owned(), reason: Some("reviewed".to_owned()) }, SuppressedFinding { finding, by: "eslint-disable-line".to_owned(), reason: None }];
        let result = GateResult { suppressed, ..GateResult::new("ward", GateStatus::Passed) };
        let json = render(&report(vec![result]), false, false, SeverityThreshold::Warning, None);
        let value: Value = serde_json::from_str(&json).expect("only JSON");
        let listed = value["checks"][0]["suppressedByProject"].as_array().expect("suppressed").clone();
        assert_eq!(listed.len(), 2);
        assert_eq!((listed[0]["suppressedBy"].as_str(), listed[0]["reason"].as_str(), listed[0]["file"].as_str()), (Some("eslint-disable-next-line"), Some("reviewed"), Some("src/a.js")));
        assert_eq!((listed[1]["suppressedBy"].as_str(), listed[1].get("reason")), (Some("eslint-disable-line"), None));
        assert_eq!(value["checks"][0]["findings"].as_array().map(Vec::len), Some(0));
    }

    #[test]
    fn every_finding_has_a_scope() {
        let at = |file: &str| Finding { tool: "ward".to_owned(), rule_id: "ward:x/y".to_owned(), severity: crate::domain::finding::FindingSeverity::Error, message: "m".to_owned(), file: Some(file.to_owned()), line: None, column: None, help_uri: None, path: Vec::new(), flow_confidence: None, assumptions: Vec::new(), certainty: Certainty::High, test_code: false };
        assert!(finding_json(&at("src/a.js")).to_string().ends_with("\"scope\":\"production\"}"));
        assert!(finding_json(&at("tests/a.test.js")).to_string().ends_with("\"scope\":\"test\"}"));
    }

    #[test]
    fn a_finding_marked_as_test_code_has_the_test_scope_on_a_production_path() {
        let marked = Finding { test_code: true, ..finding_of("src/lib.rs") };
        assert!(finding_json(&marked).to_string().ends_with("\"scope\":\"test\"}"));
        assert!(finding_json(&finding_of("src/lib.rs")).to_string().ends_with("\"scope\":\"production\"}"));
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
        let json = render(&report, true, true, SeverityThreshold::Info, None);
        assert!(json.contains("\"stdout\":\"\",\"stderr\":\"boom\\n\",\"summary\":\"UNAVAILABLE\",\"output\":\"boom\\n\""), "{json}");
        assert!(json.contains("\"scope\":\"narrowed\",\"prerequisite\":{\"kind\":\"executable\",\"executable\":\"t\""), "{json}");
        assert!(json.contains("\"policies\":[{\"name\":\"strict\",\"passed\":false"));
        assert!(json.ends_with("\"partial\":{\"paths\":[\"a.py\"]}}"));
    }

    #[test]
    fn findings_are_listed_with_their_optional_fields_and_counted() {
        use crate::domain::finding::{FindingSeverity, GateFindings};
        let plain = Finding {
            tool: "ward".to_owned(),
            rule_id: "ward:python/x".to_owned(),
            severity: FindingSeverity::Warning,
            message: "m".to_owned(),
            file: Some("a.py".to_owned()),
            line: Some(2),
            column: None,
            help_uri: None,
            path: Vec::new(),
            flow_confidence: None, certainty: Certainty::High, test_code: false,
            assumptions: Vec::new(),
        };
        let flow = Finding {
            help_uri: Some("https://x".to_owned()),
            path: vec![FindingStep { file: "a.py".to_owned(), line: 1, column: 2, message: "source".to_owned() }],
            flow_confidence: Some("possible".to_owned()),
            assumptions: vec!["assumed".to_owned()],
            ..plain.clone()
        };
        let result = GateResult {
            errors: Some(0),
            warnings: Some(2),
            findings: GateFindings::of(vec![plain, flow]).with_limit(1),
            ..GateResult::new("ward", GateStatus::Failed)
        };
        let json = render(&report(vec![result]), false, false, SeverityThreshold::Warning, None);
        assert!(json.contains("\"errors\":0,\"warnings\":2,\"findings\":[{\"tool\":\"ward\",\"rule\":\"ward:python/x\",\"severity\":\"warning\",\"certainty\":\"high\",\"message\":\"m\",\"file\":\"a.py\",\"line\":2,\"scope\":\"production\"}],\"findingsTotal\":2,\"findingsHidden\":0,\"findingsTruncated\":true"), "{json}");
        let all = GateResult { findings: GateFindings::of(vec![Finding { path: vec![FindingStep { file: "a.py".to_owned(), line: 1, column: 2, message: "source".to_owned() }], flow_confidence: Some("possible".to_owned()), assumptions: vec!["assumed".to_owned()], help_uri: Some("https://x".to_owned()), ..finding_of("a.py") }]), ..GateResult::new("g", GateStatus::Failed) };
        let flow_json = render(&report(vec![all]), false, false, SeverityThreshold::Warning, None);
        assert!(flow_json.contains("\"helpUri\":\"https://x\",\"path\":[{\"file\":\"a.py\",\"line\":1,\"column\":2,\"message\":\"source\"}],\"flowConfidence\":\"possible\",\"assumptions\":[\"assumed\"]"), "{flow_json}");
    }

    #[test]
    fn low_confidence_findings_are_always_listed_with_the_field_and_counted_apart() {
        use crate::domain::finding::GateFindings;
        let low = Finding { certainty: Certainty::Low, ..finding_of("a.py") };
        let result = GateResult { errors: Some(1), findings: GateFindings::of(vec![finding_of("b.py"), low]).with_limit(1), ..GateResult::new("ward", GateStatus::Failed) };
        let json = render(&report(vec![result]), false, false, SeverityThreshold::Error, None);
        let value: Value = serde_json::from_str(&json).expect("only JSON");
        let check = &value["checks"][0];
        let listed: Vec<(&str, Option<&str>)> = check["findings"].as_array().expect("findings").iter().map(|f| (f["file"].as_str().expect("file"), f["confidence"].as_str())).collect();
        assert_eq!(listed, [("b.py", None), ("a.py", Some("low"))]);
        assert_eq!((check["findingsTotal"].as_u64(), check["findingsLow"].as_u64()), (Some(1), Some(1)));
    }

    #[test]
    fn every_finding_has_a_certainty_and_the_counts_add_up_to_the_list() {
        use crate::domain::finding::GateFindings;
        let low = |file: &str| Finding { certainty: Certainty::Low, ..finding_of(file) };
        let hidden = Finding { severity: crate::domain::finding::FindingSeverity::Warning, ..finding_of("hidden.py") };
        let findings = vec![finding_of("a.py"), finding_of("b.py"), hidden, low("c.py"), low("d.py")];
        let result = GateResult { errors: Some(2), findings: GateFindings::of(findings), ..GateResult::new("ward", GateStatus::Failed) };
        let json = render(&report(vec![result]), false, false, SeverityThreshold::Error, None);
        let value: Value = serde_json::from_str(&json).expect("only JSON");
        let check = &value["checks"][0];
        let listed = check["findings"].as_array().expect("findings");
        let certainties: Vec<&str> = listed.iter().map(|f| f["certainty"].as_str().expect("certainty")).collect();
        assert_eq!(certainties, ["high", "high", "low", "low"]);
        let count = |key: &str| check[key].as_u64().expect(key);
        assert_eq!((count("findingsTotal"), count("findingsHidden"), count("findingsLow")), (3, 1, 2));
        assert!(!check["findingsTruncated"].as_bool().expect("truncated"));
        let listed_high = count("findingsTotal") - count("findingsHidden");
        assert_eq!(listed_high + count("findingsLow"), listed.len() as u64);
    }

    #[test]
    fn a_report_without_low_findings_counts_zero_of_them() {
        let json = render(&report(vec![GateResult::new("ok", GateStatus::Passed)]), false, false, SeverityThreshold::Warning, None);
        let value: Value = serde_json::from_str(&json).expect("only JSON");
        assert_eq!(value["checks"][0]["findingsLow"].as_u64(), Some(0));
    }

    /// #1300: the report written as it is built is the compact text of the document it parses
    /// back to, field order included, with every optional part present.
    #[test]
    fn a_check_after_an_edit_says_how_many_project_rules_wait_and_any_other_check_says_nothing() {
        let rendered = |waiting| {
            let result = GateResult { project_rules_not_run: waiting, ..GateResult::new("ward", GateStatus::Passed) };
            render(&report(vec![result]), false, false, SeverityThreshold::Warning, None)
        };
        assert!(rendered(3).contains("\"projectRulesNotRun\":3,"), "{}", rendered(3));
        assert!(!rendered(0).contains("projectRulesNotRun"));
    }

    #[test]
    fn the_written_report_is_the_compact_text_of_its_own_document() {
        use crate::domain::finding::GateFindings;
        let skipped = SkippedFile { path: "big.py".to_owned(), reason: "too-large", bytes: Some(9), nodes_limit: None };
        let failed = GateResult { errors: Some(1), warnings: Some(0), stdout: "out".to_owned(), findings: GateFindings::of(vec![finding_of("a.py"), finding_of("tests/b.py")]), files: Some(FileCounts { analysed: 1, from_cache: 1 }), skipped_files: vec![skipped], ..GateResult::new("ward", GateStatus::Failed) };
        let empty = GateResult::new("tests", GateStatus::Passed);
        let mut full = report(vec![failed, empty]);
        full.partial_paths = vec!["a.py".to_owned()];
        let outcome = LearningOutcome::default();
        let mut written = Vec::new();
        write(&mut written, &full, (true, true, SeverityThreshold::Info), Some((&outcome, 3))).expect("written");
        let text = String::from_utf8(written).expect("utf-8");
        let value: Value = serde_json::from_str(&text).expect("only JSON");
        assert_eq!(value.to_string(), text);
        assert_eq!(render(&full, true, true, SeverityThreshold::Info, Some((&outcome, 3))), text);
        assert_eq!(value["checks"][0]["findings"].as_array().map(Vec::len), Some(2));
        assert_eq!(value["checks"][1]["findings"], json!([]));
    }

    fn finding_of(file: &str) -> Finding {
        Finding {
            tool: "ward".to_owned(),
            rule_id: "r".to_owned(),
            severity: crate::domain::finding::FindingSeverity::Error,
            message: "m".to_owned(),
            file: Some(file.to_owned()),
            line: Some(1),
            column: Some(1),
            help_uri: None,
            path: Vec::new(),
            flow_confidence: None, certainty: Certainty::High, test_code: false,
            assumptions: Vec::new(),
        }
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

/// The report against the committed contract fixtures of 0.12.x (`LearningJsonContractTest`).
#[cfg(test)]
mod learning_contract_tests {
    use super::*;
    use crate::domain::gate::{GateResult, GateStatus};
    use crate::domain::learning::LearningPrompt;
    use crate::domain::project::{BuildTool, Framework, Language, Project};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    fn fixture(name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/fixtures/learning-contracts").join(name);
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    fn report() -> CheckReport {
        let project = Project::new(PathBuf::from("/project"), Language::Java, BuildTool::Maven, Framework::SpringBoot);
        let tests = GateResult { command: vec!["./mvnw".to_owned(), "test".to_owned()], duration: Duration::from_millis(3847), ..GateResult::new("tests", GateStatus::Passed) };
        CheckReport::new(project, vec![tests])
    }

    #[test]
    fn a_report_with_learning_matches_its_contract_fixture() {
        let prompt = LearningPrompt { key: "pmd:UnusedLocalVariable".to_owned(), gate: "pmd".to_owned(), rule: "UnusedLocalVariable".to_owned(), occurrences: 2, summary: "Avoid unused local variables such as 'x'.".to_owned() };
        let outcome = LearningOutcome { prompts: vec![prompt], ..LearningOutcome::default() };
        assert_eq!(render(&report(), false, false, SeverityThreshold::Warning, Some((&outcome, 2))), fixture("report-with-learning.json").trim_end());
    }

    #[test]
    fn a_report_without_learning_omits_the_learning_object_and_the_optional_fields() {
        let json = render(&report(), false, false, SeverityThreshold::Warning, None);
        assert_eq!(json, fixture("report-no-learning.json").trim_end());
        assert!(!json.contains("learning") && !json.contains("errors") && !json.contains("warnings"));
    }

    #[test]
    fn an_error_report_matches_its_contract_fixture() {
        assert_eq!(error("bad config"), fixture("report-error.json").trim_end());
    }
}
