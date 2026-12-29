//! The learning store and the hook instruction against the committed contract fixtures
//! (`testdata/fixtures/learning-contracts`), which 0.12.x wrote and read.
#![forbid(unsafe_code)]

use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_cli::domain::learning::{LearningLedger, LearningPrompt, LearningRecord, LearningState, LearningStore};
use ward_cli::infrastructure::learning::JsonLearningStore;

const TIME: &str = "2026-01-01T00:00:00Z";
const EXAMPLE: &str = "Avoid unused local variables such as 'x'.";

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/fixtures/learning-contracts").join(name);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The records of a store document; their order is not part of the contract.
fn records_of(json: &str) -> BTreeMap<String, Value> {
    let document: Value = serde_json::from_str(json).expect("json");
    document["records"].as_object().expect("records").iter().map(|(key, record)| (key.clone(), record.clone())).collect()
}

/// A temporary project root, removed when dropped.
struct Root(PathBuf);

impl Root {
    fn new() -> Root {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-learning-contract-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        fs::create_dir_all(dir.join(".ward")).expect("create");
        Root(dir)
    }

    fn store(&self) -> String {
        fs::read_to_string(self.0.join(".ward/learning.json")).expect("store")
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&self.0));
    }
}

fn record(key: &str, summary: &str, occurrences: u32, state: LearningState, seen: (&str, &str), prompted: bool) -> (String, LearningRecord) {
    let (gate, rule) = key.split_once(':').expect("gate:rule");
    let record = LearningRecord { key: key.to_owned(), gate: gate.to_owned(), rule: rule.to_owned(), summary: summary.to_owned(), occurrences, state, first_seen: seen.0.to_owned(), last_seen: seen.1.to_owned(), prompted };
    (key.to_owned(), record)
}

/// The ledger the fixture `store-ledger.json` holds.
fn ledger() -> LearningLedger {
    LearningLedger {
        records: [
            record("pmd:UnusedLocalVariable", "Unicode ✓ and \"quotes\" — строка", 2, LearningState::Resolved, (TIME, TIME), true),
            record("checkstyle:MagicNumber", "escapes \n \t \\", 1, LearningState::Failing, ("2026-01-01T00:00:05Z", "2026-01-01T00:00:09Z"), false),
        ]
        .into_iter()
        .collect(),
    }
}

#[test]
fn the_store_fixture_loads_back_to_the_same_values_and_saves_the_same_records() {
    let root = Root::new();
    fs::write(root.0.join(".ward/learning.json"), fixture("store-ledger.json")).expect("fixture");
    let loaded = JsonLearningStore.load(&root.0).expect("load").expect("a ledger");
    assert_eq!(loaded, ledger());
    JsonLearningStore.save(&root.0, &loaded).expect("save");
    assert_eq!(records_of(&root.store()), records_of(&fixture("store-ledger.json")));
}

#[test]
fn the_saved_store_matches_the_fixture_including_unicode_escapes_and_timestamps() {
    let root = Root::new();
    JsonLearningStore.save(&root.0, &ledger()).expect("save");
    let saved = root.store();
    assert_eq!(records_of(&saved), records_of(&fixture("store-ledger.json")));
    for part in ["Unicode ✓ and \\\"quotes\\\" — строка", TIME, "escapes \\n \\t \\\\"] {
        assert!(saved.contains(part), "{part}: {saved}");
    }
    for absent in ["stdout", "stderr", "command"] {
        assert!(!saved.contains(absent), "{absent}: {saved}");
    }
}

#[test]
fn an_empty_ledger_round_trips() {
    let root = Root::new();
    JsonLearningStore.save(&root.0, &LearningLedger::default()).expect("save");
    assert_eq!(root.store(), "{\"formatVersion\":2,\"records\":{}}");
    assert_eq!(JsonLearningStore.load(&root.0), Ok(Some(LearningLedger::default())));
}

#[test]
fn the_hook_instruction_matches_the_contract_fixture() {
    let prompt = LearningPrompt { key: "pmd:UnusedLocalVariable".to_owned(), gate: "pmd".to_owned(), rule: "UnusedLocalVariable".to_owned(), occurrences: 2, summary: EXAMPLE.to_owned() };
    let hook: Value = serde_json::from_str(&fixture("hook-posttooluse.json")).expect("json");
    assert_eq!(hook["hookSpecificOutput"]["hookEventName"], "PostToolUse");
    assert_eq!(hook["hookSpecificOutput"]["additionalContext"], prompt.instruction());
}
