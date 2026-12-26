use super::*;
use crate::domain::finding::{Certainty, Finding, FindingSeverity, RuleCount, SuppressedFinding};
use crate::domain::gate::{FileCounts, GateResult, GateStatus};
use crate::domain::project::{BuildTool, Framework, Language};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

const KNOWN: &str = "ward:java/empty-catch-block";
const ID: &str = "3f2b8c1a-9d4e-4a7b-8c21-5e6f7a8b9c0d";
const SCHEMA: &str = include_str!("../../../../../testdata/telemetry/event.schema.json");
/// The examples the relay is validated against, in the order the fixture builds the events.
const EXAMPLES: [&str; 3] = [
    include_str!("../../../../../testdata/telemetry/examples/check_finished.json"),
    include_str!("../../../../../testdata/telemetry/examples/init_finished.json"),
    include_str!("../../../../../testdata/telemetry/examples/internal_error.json"),
];
const SECRET_RULE: &str = "ward:secrets/aws-key";
/// Text that is in the input of the events and must be in none of them.
const PRIVATE: [&str; 9] = ["acme", "/home/jane", "Payment", "own-rule", "nightly-jane", "leaks", "aws", "secrets", "boom"];

#[derive(Clone)]
struct Stored(Rc<RefCell<Consent>>);

impl ConsentStore for Stored {
    fn read(&self) -> Consent {
        self.0.borrow().clone()
    }
    fn write(&self, consent: &Consent) -> Result<(), String> {
        *self.0.borrow_mut() = consent.clone();
        Ok(())
    }
}

#[derive(Clone, Default)]
struct Sent(Rc<RefCell<Vec<Event>>>);

impl EventSink for Sent {
    fn send(&self, event: &Event) {
        self.0.borrow_mut().push(event.clone());
    }
}

struct Fixture {
    telemetry: Telemetry,
    consent: Stored,
    detached: Sent,
    direct: Sent,
    ids: Rc<Cell<u32>>,
}

fn host() -> Host {
    Host { version: "1.2.3".to_owned(), os: "linux", arch: "x86_64", ci: false, do_not_track: false, interactive: true }
}

fn fixture(consent: Consent, host: Host) -> Fixture {
    let consent = Stored(Rc::new(RefCell::new(consent)));
    let (detached, direct, ids) = (Sent::default(), Sent::default(), Rc::new(Cell::new(0)));
    let counter = Rc::clone(&ids);
    let telemetry = Telemetry {
        store: Some(Box::new(consent.clone())),
        senders: Some(Senders { detached: Box::new(detached.clone()), direct: Box::new(direct.clone()) }),
        host,
        known_rules: [KNOWN, SECRET_RULE].into_iter().map(str::to_owned).collect(),
        new_id: Box::new(move || {
            counter.set(counter.get() + 1);
            ID.to_owned()
        }),
    };
    Fixture { telemetry, consent, detached, direct, ids }
}

fn granted() -> Consent {
    Consent::Granted(ID.to_owned())
}

fn finding(rule: &str) -> Finding {
    Finding {
        tool: "ward".to_owned(),
        rule_id: rule.to_owned(),
        severity: FindingSeverity::Error,
        message: "boom in /home/jane/acme/Payment.java".to_owned(),
        file: Some("acme/Payment.java".to_owned()),
        line: Some(3),
        column: None,
        help_uri: None,
        path: Vec::new(),
        flow_confidence: None,
        assumptions: Vec::new(),
        certainty: Certainty::High,
        test_code: false,
    }
}

fn gate(name: &str, gate_type: &str, status: GateStatus, rules: &[(&str, usize)]) -> GateResult {
    GateResult {
        rules: rules.iter().map(|(rule, count)| RuleCount { rule: (*rule).to_owned(), category: "acme".to_owned(), count: *count }).collect(),
        stdout: "boom /home/jane".to_owned(),
        summary: Some("Payment".to_owned()),
        ..GateResult::new(name, status).with_type(gate_type)
    }
}

/// A project full of its own names, with a failed secrets gate.
fn report() -> CheckReport {
    let project = Project::new(PathBuf::from("/home/jane/acme"), Language::Java, BuildTool::Maven, Framework::None);
    let ward = GateResult {
        files: Some(FileCounts { analysed: 100, from_cache: 40 }),
        suppressed: vec![SuppressedFinding { finding: finding(KNOWN), by: "Payment".to_owned(), reason: Some("boom".to_owned()) }],
        ..gate("acme-ward", "ward", GateStatus::Passed, &[(KNOWN, 2), ("ward:acme/own-rule", 7), (SECRET_RULE, 1)])
    };
    let secrets = GateResult { files: Some(FileCounts { analysed: 90_000, from_cache: 0 }), ..gate("leaks", "secrets", GateStatus::Failed, &[(SECRET_RULE, 4)]) };
    let own = gate("acme-lint", "acme-type", GateStatus::Failed, &[("own-rule", 1)]);
    let skipped = gate("nightly-jane", "mutation", GateStatus::Skipped, &[]);
    CheckReport::new(project, vec![ward, secrets, own, gate("acme-tests", "tests", GateStatus::Passed, &[]), skipped])
}

fn run(profiles: &[String]) -> CheckRun<'_> {
    CheckRun { profiles, gates_named: false, partial: false, fail_fast: false, elapsed: Duration::from_millis(1500) }
}

fn all_events(telemetry: &Telemetry) {
    let report = report();
    let profiles = vec!["ci".to_owned(), "nightly-jane".to_owned()];
    telemetry.check_finished(&report, &run(&profiles));
    let selection = InitSelection {
        preset: None,
        gates: vec!["tests".to_owned(), "secrets".to_owned(), "acme-gate".to_owned()],
        integrations: vec!["acme".to_owned()],
        architecture: "acme".to_owned(),
        quality_hooks: false,
        ci: None,
        architecture_chosen: false,
        agent_files: Default::default(),
        replace_scripts: false,
    };
    telemetry.init_finished(&[(&report.project, &selection)], Some(InitStep::Write));
    telemetry.crashed("check");
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// Checks `value` against the parts of JSON Schema the contract uses.
fn conforms(schema: &Value, root: &Value, value: &Value) -> bool {
    let Some(rules) = schema.as_object() else { return false };
    rules.iter().all(|(rule, limit)| {
        let number = limit.as_u64().unwrap_or_default();
        match rule.as_str() {
            "$ref" => conforms(&root["$defs"][limit.as_str().unwrap().rsplit('/').next().unwrap()], root, value),
            "type" => match limit.as_str().unwrap() {
                "object" => value.is_object(),
                "array" => value.is_array(),
                "string" => value.is_string(),
                "integer" => value.is_u64(),
                _ => value.is_boolean(),
            },
            "const" => value == limit,
            "enum" => limit.as_array().unwrap().contains(value),
            "pattern" => value.as_str().is_some_and(|text| regex::Regex::new(limit.as_str().unwrap()).unwrap().is_match(text)),
            "maxLength" => value.as_str().is_some_and(|text| text.len() as u64 <= number),
            "minimum" => value.as_u64().is_some_and(|found| found >= number),
            "maximum" => value.as_u64().is_some_and(|found| found <= number),
            "maxItems" => value.as_array().is_some_and(|items| items.len() as u64 <= number),
            "items" => value.as_array().is_some_and(|items| items.iter().all(|item| conforms(limit, root, item))),
            "required" => limit.as_array().unwrap().iter().all(|key| value.get(key.as_str().unwrap()).is_some()),
            "properties" => limit.as_object().unwrap().iter().all(|(key, inner)| value.get(key).is_none_or(|found| conforms(inner, root, found))),
            "additionalProperties" if *limit == Value::Bool(false) => value.as_object().is_some_and(|fields| fields.keys().all(|key| schema["properties"].get(key).is_some())),
            "additionalProperties" => value.as_object().is_some_and(|fields| fields.values().all(|found| conforms(limit, root, found))),
            "maxProperties" => value.as_object().is_some_and(|fields| fields.len() as u64 <= number),
            "propertyNames" => value.as_object().is_some_and(|fields| fields.keys().all(|key| conforms(limit, root, &json!(key)))),
            "not" => !conforms(limit, root, value),
            "oneOf" => limit.as_array().unwrap().iter().filter(|inner| conforms(inner, root, value)).count() == 1,
            "$schema" | "$defs" | "title" | "description" => true,
            _ => false,
        }
    })
}

#[test]
fn every_event_holds_only_the_listed_fields() {
    let fixture = fixture(granted(), host());
    all_events(&fixture.telemetry);
    let sent = fixture.detached.0.borrow();
    assert_eq!(sent.len(), EXAMPLES.len());
    let schema = parsed(SCHEMA);
    for (event, example) in sent.iter().zip(EXAMPLES) {
        let text = event.encode();
        assert_eq!(parsed(&text), parsed(example));
        assert!(conforms(&schema, &schema, &parsed(&text)), "{text}");
        PRIVATE.iter().for_each(|private| assert!(!text.contains(private), "{private} in {text}"));
    }
}

#[test]
fn the_contract_refuses_anything_it_does_not_list() {
    let schema = parsed(SCHEMA);
    let [check, ..] = EXAMPLES;
    let breaks = [("/installation_id", json!("jane")), ("/event", json!("internal_error")), ("/properties/gates_passed", json!(["acme"])), ("/properties/rule_findings", json!({ "ward:secrets/aws-key": 1 })), ("/properties/duration_ms", json!(-1))];
    for (field, wrong) in breaks {
        let mut event = parsed(check);
        *event.pointer_mut(field).unwrap() = wrong;
        assert!(!conforms(&schema, &schema, &event), "{field}");
    }
    let mut extra = parsed(check);
    extra["properties"]["path"] = json!("a");
    assert!(!conforms(&schema, &schema, &extra));
}

#[test]
fn a_check_with_too_many_rules_is_sent_without_them() {
    let rules: Vec<String> = (0..1000).map(|at| format!("ward:java/a-rule-with-a-long-name-{at}")).collect();
    let mut fixture = fixture(granted(), host());
    fixture.telemetry.known_rules = rules.iter().cloned().collect();
    let counts: Vec<(&str, usize)> = rules.iter().map(|rule| (rule.as_str(), 1)).collect();
    let report = CheckReport::new(report().project, vec![gate("ward", "ward", GateStatus::Failed, &counts)]);
    fixture.telemetry.check_finished(&report, &run(&[]));
    let event = fixture.detached.0.borrow()[0].clone();
    assert!(event.encode().len() <= 32 * 1024);
    assert!(!event.properties.contains_key("rule_findings") && !event.properties.contains_key("rule_suppressions"));
    assert_eq!(event.properties["gates_failed"], json!(["ward"]));
    assert!(conforms(&parsed(SCHEMA), &parsed(SCHEMA), &parsed(&event.encode())));
}

#[test]
fn nothing_is_sent_without_consent_or_when_the_environment_turns_it_off() {
    let quiet = [
        (Consent::Unanswered, host()),
        (Consent::Declined, host()),
        (granted(), Host { ci: true, ..host() }),
        (granted(), Host { do_not_track: true, ..host() }),
    ];
    for (consent, host) in quiet {
        let fixture = fixture(consent.clone(), host);
        all_events(&fixture.telemetry);
        fixture.telemetry.forward(EXAMPLES[2]);
        assert!(fixture.detached.0.borrow().is_empty() && fixture.direct.0.borrow().is_empty(), "{consent:?}");
        assert_eq!(fixture.ids.get(), 0);
    }
}

#[test]
fn a_build_without_a_service_never_asks_sends_or_turns_on() {
    let mut fixture = fixture(granted(), host());
    fixture.telemetry.senders = None;
    all_events(&fixture.telemetry);
    assert!(fixture.detached.0.borrow().is_empty());
    assert_eq!(fixture.telemetry.status(), Err(Unavailable::NoService));
    assert_eq!(fixture.telemetry.answer(true), Err(Unavailable::NoService.message().to_owned()));
    *fixture.consent.0.borrow_mut() = Consent::Unanswered;
    assert!(!fixture.telemetry.should_ask());
    fixture.telemetry.store = None;
    assert_eq!(fixture.telemetry.turn_off(), Ok(()));
}

#[test]
fn without_a_home_telemetry_is_unavailable() {
    let mut fixture = fixture(granted(), host());
    fixture.telemetry.store = None;
    assert_eq!(fixture.telemetry.status(), Err(Unavailable::NoHome));
    all_events(&fixture.telemetry);
    assert!(fixture.detached.0.borrow().is_empty());
}

#[test]
fn init_asks_only_a_person_who_has_not_answered() {
    assert!(fixture(Consent::Unanswered, host()).telemetry.should_ask());
    let hosts = [Host { ci: true, ..host() }, Host { do_not_track: true, ..host() }, Host { interactive: false, ..host() }];
    hosts.into_iter().for_each(|host| assert!(!fixture(Consent::Unanswered, host).telemetry.should_ask()));
    assert!(!fixture(Consent::Declined, host()).telemetry.should_ask());
    assert!(!fixture(granted(), host()).telemetry.should_ask());
}

#[test]
fn an_id_exists_only_after_a_yes_and_off_deletes_it() {
    let fixture = fixture(Consent::Unanswered, host());
    fixture.telemetry.answer(false).unwrap();
    assert_eq!((fixture.consent.read(), fixture.ids.get()), (Consent::Declined, 0));
    fixture.telemetry.answer(true).unwrap();
    fixture.telemetry.answer(true).unwrap();
    assert_eq!((fixture.consent.read(), fixture.ids.get()), (granted(), 1));
    assert_eq!(fixture.telemetry.status(), Ok(Status { consent: granted(), turned_off_by: Vec::new() }));
    fixture.telemetry.turn_off().unwrap();
    assert_eq!(fixture.consent.read(), Consent::Declined);
    all_events(&fixture.telemetry);
    assert!(fixture.detached.0.borrow().is_empty());
}

#[test]
fn only_the_event_of_this_installation_is_forwarded() {
    let fixture = fixture(granted(), host());
    fixture.telemetry.crashed("format");
    let line = fixture.detached.0.borrow()[0].encode();
    fixture.telemetry.forward("not an event");
    fixture.telemetry.forward(&line.replace("\"schema\":1", "\"schema\":2"));
    fixture.telemetry.forward(&line.replacen('{', "{\"extra\":1,", 1));
    fixture.telemetry.forward(&line.replace(ID, "another"));
    assert!(fixture.direct.0.borrow().is_empty());
    fixture.telemetry.forward(&line);
    assert_eq!(*fixture.direct.0.borrow(), *fixture.detached.0.borrow());
}

#[test]
fn a_fail_fast_stop_at_the_secrets_gate_sends_nothing() {
    let fixture = fixture(granted(), host());
    fixture.telemetry.check_finished(&report(), &CheckRun { fail_fast: true, ..run(&[]) });
    assert!(fixture.detached.0.borrow().is_empty());
}

#[test]
fn profiles_and_partial_checks_say_only_what_ward_names() {
    let fixture = fixture(granted(), host());
    fixture.telemetry.check_finished(&report(), &CheckRun { partial: true, ..run(&[]) });
    fixture.telemetry.check_finished(&report(), &CheckRun { gates_named: true, ..run(&[]) });
    fixture.telemetry.check_finished(&report(), &run(&[]));
    let sent = fixture.detached.0.borrow();
    let profiles: Vec<&Value> = sent.iter().map(|event| &event.properties["profiles"]).collect();
    assert_eq!(profiles, [&json!(["edit"]), &json!([]), &json!(["default"])]);
    assert!(!sent[0].properties.contains_key("project_size"));
}

#[test]
fn no_telemetry_module_knows_a_provider() {
    let sources = [
        include_str!("../../domain/telemetry/mod.rs"),
        include_str!("mod.rs"),
        include_str!("check.rs"),
        include_str!("../../infrastructure/telemetry/mod.rs"),
        include_str!("../../infrastructure/telemetry/consent_file.rs"),
        include_str!("../../infrastructure/telemetry/detached.rs"),
        include_str!("../../infrastructure/telemetry/service.rs"),
        include_str!("../../infrastructure/cli/telemetry_command.rs"),
        include_str!("../../infrastructure/cli/args/telemetry.rs"),
    ];
    for source in sources {
        for word in ["api_key", "distinct_id", "$process", "$geoip"] {
            assert!(!source.contains(word), "{word}");
        }
    }
}
