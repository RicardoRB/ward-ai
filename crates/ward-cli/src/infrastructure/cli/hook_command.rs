//! `ward hook claude-code` and `ward hook native`: the hooks the agent integrations register. They
//! always answer the agent with an exit code, and a failure never lets an unchecked turn pass.

use super::args::HookArgs;
use super::check_command::{Environment, Services};
use super::emit;
use super::integrate_command::{directory, AgentServices};
use crate::application::agent::NativeHookProtocol;
use crate::application::check_service::{CheckRunOptions, CheckService};
use crate::application::runner::NoProgress;
use crate::domain::agent::{patch_targets, NativeHookInput, NativeHookOutcome};
use crate::domain::config::WardError;
use crate::domain::gate::{CheckReport, GateResult, GateScope, GateStatus};
use crate::domain::paths;
use crate::domain::prompt::PromptInput;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const OK: i32 = 0;
const ERROR: i32 = 2;
const MAX_PAYLOAD_BYTES: usize = 1_048_576;
const MAX_FEEDBACK_CHARS: usize = 8_192;
const MAX_ITEMS: usize = 20;

pub fn run(args: &HookArgs, env: &Environment, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let directory = directory(env, args.directory.as_deref());
    match &args.agent {
        None => claude_code(args, &directory, services, out, err),
        Some(agent) => match native(agent, args.event_stdin, &directory, services, out, err) {
            Ok(code) => code,
            Err(message) => {
                emit(err, &format!("Ward native hook could not complete validation: {}\n", bounded(&message)));
                ERROR
            }
        },
    }
}

/// The fields of a Claude Code hook event that Ward reads.
#[derive(Default)]
struct ClaudeEvent {
    name: Option<String>,
    file_path: Option<String>,
    prompt: Option<String>,
    stop_hook_active: bool,
}

impl ClaudeEvent {
    fn read(agents: &AgentServices) -> ClaudeEvent {
        let mut bytes = agents.console.read_payload(MAX_PAYLOAD_BYTES);
        bytes.truncate(MAX_PAYLOAD_BYTES);
        let text = String::from_utf8_lossy(&bytes);
        if text.trim().is_empty() {
            return ClaudeEvent::default();
        }
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            log::info!("event=claude-hook-payload-ignored reason=invalid-json");
            return ClaudeEvent::default();
        };
        let text_of = |value: Option<&Value>| value.and_then(Value::as_str).map(str::to_owned);
        ClaudeEvent {
            name: text_of(value.get("hook_event_name")),
            file_path: text_of(value.get("tool_input").and_then(|input| input.get("file_path"))),
            prompt: text_of(value.get("prompt")),
            stop_hook_active: value.get("stop_hook_active").and_then(Value::as_bool).unwrap_or(false),
        }
    }
}

fn claude_code(args: &HookArgs, directory: &Path, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let Some(threshold) = u32::try_from(args.learn_after).ok().filter(|n| *n >= 1) else {
        emit(err, "--learn-after must be at least 1\n");
        return ERROR;
    };
    let agents = &services.agents;
    let event = if args.event_stdin && !agents.console.interactive() { ClaudeEvent::read(agents) } else { ClaudeEvent::default() };
    if let (Some("UserPromptSubmit"), Some(prompt)) = (event.name.as_deref(), &event.prompt) {
        if let Some(reason) = services.prompts.block_reason(directory, &PromptInput::message(prompt)) {
            emit(out, &format!("{}\n", json!({ "decision": "block", "reason": reason })));
        }
        return OK;
    }
    let stop = event.name.as_deref() == Some("Stop");
    log::info!("event=claude-hook-start kind={}", if stop { "stop" } else { "post-tool" });
    if stop {
        return claude_stop(&event, directory, services, out);
    }
    let edited: Vec<PathBuf> = event.file_path.iter().filter(|path| !path.trim().is_empty()).map(|path| directory.join(path)).collect();
    let report = match services.check.check_partial(directory, &edited, &CheckRunOptions::default(), &mut NoProgress) {
        Ok(report) => report,
        Err(error) => {
            emit(err, &format!("{}\n", failure(&error)));
            return ERROR;
        }
    };
    let learning = agents.learning.learn(&report, threshold);
    let instructions: Vec<String> = learning.prompts.iter().map(|prompt| prompt.instruction()).collect();
    let failed = !report.passed();
    if failed {
        let mut lines = vec![quality_failures(&report)];
        lines.extend(instructions);
        emit(err, &lines.iter().map(|line| format!("{line}\n")).collect::<String>());
    } else if !instructions.is_empty() {
        let context = json!({ "hookSpecificOutput": { "hookEventName": "PostToolUse", "additionalContext": instructions.join("\n") } });
        emit(out, &format!("{context}\n"));
    }
    learning.warnings.iter().for_each(|warning| emit(err, &format!("{warning}\n")));
    if failed { ERROR } else { OK }
}

fn claude_stop(event: &ClaudeEvent, directory: &Path, services: &Services, out: &mut dyn Write) -> i32 {
    if !services.agents.scope.applies(directory) {
        log::info!("event=claude-stop-skipped reason=project-unchanged");
        return OK;
    }
    let response = match services.check.check(directory, &turn_options(services, directory), &mut NoProgress) {
        Err(error) => json!({ "systemMessage": failure(&error) }),
        Ok(report) if report.passed() => return OK,
        Ok(report) if event.stop_hook_active => {
            log::info!("event=claude-stop-reported reason=already-continued");
            json!({ "systemMessage": quality_failures(&report) })
        }
        Ok(report) => {
            log::info!("event=claude-stop-blocked");
            json!({ "decision": "block", "reason": quality_failures(&report) })
        }
    };
    emit(out, &format!("{response}\n"));
    OK
}

/// A turn-end check names the files the turn changed, so an edited file that looks minified is
/// analysed all the same.
fn turn_options(services: &Services, project: &Path) -> CheckRunOptions {
    CheckRunOptions { named: services.agents.scope.turn_files(project), ..CheckRunOptions::default() }
}

fn failure(error: &WardError) -> String {
    format!("ward: {error}")
}

/// One line per failed gate that did not skip: its summary, else its status.
fn quality_failures(report: &CheckReport) -> String {
    let lines: Vec<String> = report
        .results
        .iter()
        .filter(|result| !result.passed() && result.status != GateStatus::Skipped)
        .map(|result| format!("{}: {}", result.name, result.summary.as_deref().unwrap_or(result.status.name())))
        .collect();
    if lines.is_empty() { "Ward quality check failed".to_owned() } else { lines.join("\n") }
}

fn native(agent: &str, event_stdin: bool, directory: &Path, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> Result<i32, String> {
    let agents = &services.agents;
    let protocol = agents.integrations.find(agent).and_then(|integration| integration.protocol()).ok_or_else(|| format!("Unsupported native hook agent: {agent}"))?;
    let payload = if event_stdin { payload(agents) } else { String::new() };
    let blank = payload.trim().is_empty();
    if let Some(prompt) = protocol.parse_prompt(&payload).filter(|_| !blank) {
        if let Some(reason) = services.prompts.block_reason(directory, &prompt) {
            emit(out, &format!("{}\n", protocol.block_prompt(&reason)));
        }
        return Ok(OK);
    }
    let event = decode_event(protocol, &payload, event_stdin);
    if protocol.turn_ends(&event) {
        return turn_end(protocol, &event, directory, services, out, err);
    }
    let Some(findings) = after_edit(&event, directory, services)? else { return Ok(OK) };
    match protocol.post_edit_feedback(&findings) {
        Some(feedback) => {
            emit(out, &format!("{feedback}\n"));
            Ok(OK)
        }
        None => {
            emit(err, &format!("{findings}\n"));
            Ok(ERROR)
        }
    }
}

/// The event of the payload: none when the hook reads no stdin, an unreadable one for a blank or foreign payload.
fn decode_event(protocol: &dyn NativeHookProtocol, payload: &str, event_stdin: bool) -> NativeHookInput {
    if !event_stdin {
        NativeHookInput::default()
    } else if payload.trim().is_empty() {
        NativeHookInput::unreadable()
    } else {
        protocol.parse(payload).unwrap_or_else(NativeHookInput::unreadable)
    }
}

fn payload(agents: &AgentServices) -> String {
    let bytes = agents.console.read_payload(MAX_PAYLOAD_BYTES);
    if bytes.len() > MAX_PAYLOAD_BYTES { String::new() } else { String::from_utf8_lossy(&bytes).into_owned() }
}

fn turn_end(protocol: &dyn NativeHookProtocol, event: &NativeHookInput, directory: &Path, services: &Services, out: &mut dyn Write, err: &mut dyn Write) -> Result<i32, String> {
    let mut findings = Vec::new();
    for project in services.agents.scope.turn_end_projects(directory) {
        let report = services.check.check(&project, &turn_options(services, &project), &mut NoProgress).map_err(|error| error.to_string())?;
        collect(&mut findings, directory, &project, &report);
    }
    let Some(findings) = joined(&findings) else { return Ok(OK) };
    if event.continued {
        log::info!("event=native-turn-end-reported reason=already-continued");
        emit(err, &format!("{findings}\n"));
    } else {
        log::info!("event=native-turn-end-continued");
        emit(out, &format!("{}\n", protocol.serialize(&NativeHookOutcome::Feedback(findings))));
    }
    Ok(OK)
}

fn after_edit(event: &NativeHookInput, directory: &Path, services: &Services) -> Result<Option<String>, String> {
    let edited = edited_paths(event, directory);
    let check: &CheckService = &services.check;
    let mut findings = Vec::new();
    for (project, paths) in services.agents.scope.edited_projects(directory, &edited) {
        let report = check.check_partial(&project, &paths, &CheckRunOptions::default(), &mut NoProgress).map_err(|error| error.to_string())?;
        collect(&mut findings, directory, &project, &report);
    }
    Ok(joined(&findings))
}

/// The edited file of the event, else the files its patch touches.
fn edited_paths(event: &NativeHookInput, directory: &Path) -> Vec<PathBuf> {
    if let Some(path) = event.path.as_deref().filter(|path| !path.trim().is_empty()) {
        return vec![paths::normalize(&directory.join(path))];
    }
    let mut edited: Vec<PathBuf> = Vec::new();
    for target in patch_targets(event.patch.as_deref()).unwrap_or_default() {
        let path = paths::normalize(&directory.join(&target.path));
        if !edited.contains(&path) {
            edited.push(path);
        }
    }
    edited
}

fn collect(findings: &mut Vec<String>, directory: &Path, project: &Path, report: &CheckReport) {
    if report.passed() {
        return;
    }
    let text = failure_text(report);
    if project == directory {
        findings.push(text);
    } else {
        let relative = project.strip_prefix(directory).unwrap_or(project);
        findings.push(format!("Ward checked {}:\n{text}", relative.display()));
    }
}

fn joined(findings: &[String]) -> Option<String> {
    (!findings.is_empty()).then(|| bounded(&findings.join("\n")))
}

fn failure_text(report: &CheckReport) -> String {
    if report.passed() {
        return bounded("Ward validation failed.");
    }
    let items: Vec<String> = report.results.iter().take(MAX_ITEMS).map(record).collect();
    bounded(&format!("Ward quality findings:\n{}", items.join("\n")))
}

/// A gate result in the record form 0.12.x printed (`GateResult.toString()`), findings included,
/// since the agent reads this text to fix them. A prerequisite is always an executable: the Rust
/// build reports no runtime prerequisite.
fn record(result: &GateResult) -> String {
    let optional = |value: Option<&str>| value.map_or_else(|| "null".to_owned(), str::to_owned);
    let number = |value: Option<u32>| value.map_or_else(|| "null".to_owned(), |n| n.to_string());
    let findings: Vec<String> = result.findings.confident().map(|finding| {
        format!(
            "Finding[gateId={}, tool={}, ruleId={}, severity={}, message={}, file={}, line={}, column={}, helpUri={}, path=[{}], confidence={}, assumptions=[{}]]",
            result.name,
            finding.tool,
            finding.rule_id,
            finding.severity.label().to_uppercase(),
            finding.message,
            optional(finding.file.as_deref()),
            number(finding.line),
            number(finding.column),
            optional(finding.help_uri.as_deref()),
            finding.path.iter().map(|step| format!("FindingStep[file={}, line={}, column={}, message={}]", step.file, step.line, step.column, step.message)).collect::<Vec<_>>().join(", "),
            optional(finding.flow_confidence.as_deref()),
            finding.assumptions.join(", "),
        )
    }).collect();
    let scope = result.scope.map_or("null", |scope| match scope {
        GateScope::Skipped => "SKIPPED",
        GateScope::Narrowed => "NARROWED",
        GateScope::Full => "FULL",
    });
    format!(
        "GateResult[name={}, type={}, status={}, command=[{}], exitCode={}, duration={}, stdout={}, stderr={}, summary={}, errors={}, warnings={}, findings=GateFindings[items=[{}], total={}, limit={}], scope={scope}, prerequisite={}, sections=[{}]]",
        result.name,
        result.gate_type,
        result.status.name(),
        result.command.join(", "),
        result.exit_code,
        duration(result.duration),
        result.stdout,
        result.stderr,
        optional(result.summary.as_deref()),
        number(result.errors),
        number(result.warnings),
        findings.join(", "),
        result.findings.confident().count(),
        result.findings.limit(),
        result.prerequisite.as_ref().map_or_else(|| "null".to_owned(), |missing| format!("GatePrerequisite[kind=EXECUTABLE, executable={}, required=null, detected=null, remediation={}]", missing.executable, missing.remediation)),
        result.sections.iter().map(|section| format!("GateSection[name={}, errors={}, warnings={}]", section.name, section.errors, section.warnings)).collect::<Vec<_>>().join(", "),
    )
}

/// `Duration.toString()` of Java: `PT0.25S`, `PT1M5S`, `PT2H`.
fn duration(value: Duration) -> String {
    let total = value.as_secs();
    if total == 0 && value.subsec_nanos() == 0 {
        return "PT0S".to_owned();
    }
    let (hours, minutes, seconds) = (total / 3600, total % 3600 / 60, total % 60);
    let mut text = String::from("PT");
    if hours > 0 {
        text.push_str(&format!("{hours}H"));
    }
    if minutes > 0 {
        text.push_str(&format!("{minutes}M"));
    }
    let nanos = value.subsec_nanos();
    if seconds > 0 || nanos > 0 {
        let fraction = if nanos == 0 { String::new() } else { format!(".{nanos:09}").trim_end_matches('0').to_owned() };
        text.push_str(&format!("{seconds}{fraction}S"));
    }
    text
}

/// `value` cut to the feedback bound, with an ellipsis when cut.
fn bounded(value: &str) -> String {
    let units: Vec<u16> = value.encode_utf16().collect();
    if units.len() <= MAX_FEEDBACK_CHARS {
        return value.to_owned();
    }
    format!("{}…", String::from_utf16_lossy(&units[..MAX_FEEDBACK_CHARS]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_failure_record_an_agent_reads_leaves_low_confidence_findings_out() {
        use crate::domain::finding::{Certainty, Finding, FindingSeverity, GateFindings};
        let finding = |rule: &str, certainty| Finding {
            tool: "ward".to_owned(),
            rule_id: rule.to_owned(),
            severity: FindingSeverity::Error,
            message: "m".to_owned(),
            file: Some("a.py".to_owned()),
            line: Some(1),
            column: Some(1),
            help_uri: None,
            path: Vec::new(),
            flow_confidence: None,
            assumptions: Vec::new(),
            certainty,
        };
        let items = vec![finding("ward:x/sure", Certainty::High), finding("ward:x/guess", Certainty::Low)];
        let result = GateResult { findings: GateFindings::of(items), ..GateResult::new("ward", GateStatus::Failed) };
        let text = record(&result);
        assert!(text.contains("ruleId=ward:x/sure") && !text.contains("ward:x/guess") && text.contains("total=1"), "{text}");
    }

    #[test]
    fn durations_print_like_java() {
        assert_eq!(duration(Duration::ZERO), "PT0S");
        assert_eq!(duration(Duration::from_millis(250)), "PT0.25S");
        assert_eq!(duration(Duration::from_secs(65)), "PT1M5S");
        assert_eq!(duration(Duration::from_secs(7200)), "PT2H");
    }

    #[test]
    fn bounds_long_feedback() {
        assert_eq!(bounded("short"), "short");
        let long = "x".repeat(MAX_FEEDBACK_CHARS + 5);
        assert_eq!(bounded(&long).chars().count(), MAX_FEEDBACK_CHARS + 1);
    }

    #[test]
    fn edited_paths_come_from_the_path_or_the_patch() {
        let directory = Path::new("/work");
        let event = NativeHookInput { path: Some("a/../b.txt".to_owned()), ..NativeHookInput::default() };
        assert_eq!(edited_paths(&event, directory), [PathBuf::from("/work/b.txt")]);
        let patch = NativeHookInput { patch: Some("*** Begin Patch\n*** Update File: c.rs\n*** Update File: c.rs\n*** End Patch".to_owned()), ..NativeHookInput::default() };
        assert_eq!(edited_paths(&patch, directory), [PathBuf::from("/work/c.rs")]);
    }
}
