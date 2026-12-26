//! What Ward may send about its own use, in the words of Ward only, and the ports that keep the
//! user's answer and send an event. Every field is built here from closed types or from names Ward
//! ships, so nothing of a project can reach an event.

use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// The step of `ward init` that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InitStep {
    Detection,
    Selection,
    Plan,
    Conflict,
    Write,
}

impl InitStep {
    pub fn name(self) -> &'static str {
        match self {
            InitStep::Detection => "detection",
            InitStep::Selection => "selection",
            InitStep::Plan => "plan",
            InitStep::Conflict => "conflict",
            InitStep::Write => "write",
        }
    }
}

/// The kind of an internal error; its message and trace are never kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    Panic,
}

impl ErrorKind {
    pub fn name(self) -> &'static str {
        match self {
            ErrorKind::Panic => "panic",
        }
    }
}

/// How many files a project has, as a range only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeRange {
    Below100,
    Below1000,
    Below10000,
    From10000,
}

const HUNDRED: usize = 100;
const THOUSAND: usize = 1000;
const TEN_THOUSAND: usize = 10_000;

impl SizeRange {
    pub fn of(files: usize) -> SizeRange {
        match files {
            0..HUNDRED => SizeRange::Below100,
            HUNDRED..THOUSAND => SizeRange::Below1000,
            THOUSAND..TEN_THOUSAND => SizeRange::Below10000,
            _ => SizeRange::From10000,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            SizeRange::Below100 => "<100",
            SizeRange::Below1000 => "100-999",
            SizeRange::Below10000 => "1000-9999",
            SizeRange::From10000 => ">=10000",
        }
    }
}

/// A finished `ward init`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InitFinished {
    pub languages: Vec<&'static str>,
    pub build_tools: Vec<&'static str>,
    pub presets: Vec<&'static str>,
    pub gates: Vec<String>,
    pub custom_gates: usize,
    pub failed_step: Option<InitStep>,
}

/// A finished `ward check`. The secrets gate is in none of the fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckFinished {
    pub profiles: Vec<&'static str>,
    pub languages: Vec<&'static str>,
    pub duration_ms: u64,
    pub project_size: Option<SizeRange>,
    pub cache_used: Option<bool>,
    pub passed: bool,
    pub gates_passed: Vec<String>,
    pub gates_failed: Vec<String>,
    pub custom_gates: usize,
    pub rule_findings: BTreeMap<String, usize>,
    pub rule_suppressions: BTreeMap<String, usize>,
    pub custom_rules: usize,
}

/// A crash of Ward itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InternalError {
    pub kind: ErrorKind,
    pub command: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payload {
    Init(InitFinished),
    Check(CheckFinished),
    Error(InternalError),
}

/// What every event says about the installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub version: String,
    pub os: &'static str,
    pub arch: &'static str,
    pub installation_id: String,
}

/// One event as a sender takes it: its name, what every event says and the fields of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub name: &'static str,
    pub origin: Origin,
    pub properties: Map<String, Value>,
}

/// The version of the contract in `testdata/telemetry/event.schema.json`.
const SCHEMA: u64 = 1;
const INIT: &str = "init_finished";
const CHECK: &str = "check_finished";
const ERROR: &str = "internal_error";
/// The most bytes an encoded event has.
const MOST_BYTES: usize = 32 * 1024;
/// The fields that grow with the rules of a project's findings.
const PER_RULE: [&str; 2] = ["rule_findings", "rule_suppressions"];

impl Event {
    /// An event over the size limit loses its per-rule fields, never the event.
    pub fn new(origin: Origin, payload: &Payload) -> Event {
        let (name, fields) = match payload {
            Payload::Init(init) => (INIT, init_fields(init)),
            Payload::Check(check) => (CHECK, check_fields(check)),
            Payload::Error(error) => (ERROR, json!({ "error_kind": error.kind.name(), "command": error.command })),
        };
        let mut event = Event { name, origin, properties: object(fields) };
        if event.encode().len() > MOST_BYTES {
            PER_RULE.iter().for_each(|field| drop(event.properties.remove(*field)));
        }
        event
    }

    /// The event on one line, the body a sender posts.
    pub fn encode(&self) -> String {
        json!({
            "schema": SCHEMA,
            "event": self.name,
            "installation_id": self.origin.installation_id,
            "ward_version": self.origin.version,
            "os": self.origin.os,
            "arch": self.origin.arch,
            "properties": self.properties,
        })
        .to_string()
    }

    /// The event of a line `encode` wrote by this build of Ward, on this machine.
    pub fn decode(line: &str, host: &Origin) -> Option<Event> {
        let value: Value = serde_json::from_str(line).ok()?;
        let name = [INIT, CHECK, ERROR].into_iter().find(|name| value["event"] == *name)?;
        let event = Event { name, origin: host.clone(), properties: value["properties"].as_object()?.clone() };
        (serde_json::from_str::<Value>(&event.encode()).ok()? == value).then_some(event)
    }
}

fn object(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}

fn init_fields(init: &InitFinished) -> Value {
    let mut fields = json!({
        "languages": init.languages,
        "build_tools": init.build_tools,
        "presets": init.presets,
        "gates": init.gates,
        "custom_gates": init.custom_gates,
        "succeeded": init.failed_step.is_none(),
    });
    if let Some(step) = init.failed_step {
        fields["failed_step"] = json!(step.name());
    }
    fields
}

fn check_fields(check: &CheckFinished) -> Value {
    let mut fields = json!({
        "profiles": check.profiles,
        "languages": check.languages,
        "duration_ms": check.duration_ms,
        "passed": check.passed,
        "gates_passed": check.gates_passed,
        "gates_failed": check.gates_failed,
        "custom_gates": check.custom_gates,
        "rule_findings": check.rule_findings,
        "rule_suppressions": check.rule_suppressions,
        "custom_rules": check.custom_rules,
    });
    if let Some(size) = check.project_size {
        fields["project_size"] = json!(size.name());
    }
    if let Some(cache_used) = check.cache_used {
        fields["cache_used"] = json!(cache_used);
    }
    fields
}

/// Sends an event. A failure is the sender's own affair: the caller never learns of it.
pub trait EventSink {
    fn send(&self, event: &Event);
}

/// What the user answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Consent {
    Unanswered,
    Declined,
    /// The user agreed; the random id of this installation.
    Granted(String),
}

/// Keeps the answer of the user, outside any project.
pub trait ConsentStore {
    /// The stored answer; `Unanswered` when there is none or it cannot be read.
    fn read(&self) -> Consent;
    fn write(&self, consent: &Consent) -> Result<(), String>;
}
