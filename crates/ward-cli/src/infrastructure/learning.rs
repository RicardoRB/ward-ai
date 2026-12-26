//! The learning ledger in `.ward/learning.json`, written atomically, and the clock that dates it.

use crate::infrastructure::best_effort::best_effort;
use crate::domain::learning::{self, LearningLedger, LearningRecord, LearningState, LearningStore, FORMAT_VERSION, MAX_SUMMARY_LENGTH};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const DIRECTORY: &str = ".ward";
const FILE: &str = "learning.json";
/// Version 1 tracked gate statuses, which cannot be mapped to rules, so it starts over.
const LEGACY_FORMAT_VERSION: u64 = 1;

#[derive(Default)]
pub struct JsonLearningStore;

/// The current instant as the learning ledger records it.
pub fn system_instant() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    learning::instant(now.as_secs(), now.subsec_nanos())
}

impl LearningStore for JsonLearningStore {
    fn load(&self, root: &Path) -> Result<Option<LearningLedger>, String> {
        let path = root.join(DIRECTORY).join(FILE);
        if !path.exists() {
            return Ok(None);
        }
        let unreadable = || format!("Could not read learning store {}", path.display());
        let text = fs::read_to_string(&path).map_err(|_| unreadable())?;
        let file: Value = serde_json::from_str(&text).map_err(|_| unreadable())?;
        ledger(&file).map(Some)
    }

    fn save(&self, root: &Path, ledger: &LearningLedger) -> Result<(), String> {
        let directory = root.join(DIRECTORY);
        let target = directory.join(FILE);
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let temporary: PathBuf = directory.join(format!("{FILE}.{nanos}.tmp"));
        let written = fs::create_dir_all(&directory).and_then(|()| fs::write(&temporary, document(ledger))).and_then(|()| fs::rename(&temporary, &target));
        // A failed cleanup must not hide the original persistence error.
        best_effort("temporary-file-removal-failed", fs::remove_file(&temporary));
        written.map_err(|_| format!("Could not write learning store {}", target.display()))
    }
}

fn document(ledger: &LearningLedger) -> String {
    let records: Map<String, Value> = ledger.records.iter().map(|(key, record)| (key.clone(), record_json(record))).collect();
    json!({ "formatVersion": FORMAT_VERSION, "records": records }).to_string()
}

fn record_json(record: &LearningRecord) -> Value {
    json!({
        "key": record.key,
        "gate": record.gate,
        "rule": record.rule,
        "summary": record.summary,
        "occurrences": record.occurrences,
        "state": record.state.name(),
        "firstSeen": record.first_seen,
        "lastSeen": record.last_seen,
        "prompted": record.prompted,
    })
}

fn ledger(file: &Value) -> Result<LearningLedger, String> {
    let version = file.get("formatVersion").and_then(Value::as_u64);
    if version == Some(LEGACY_FORMAT_VERSION) {
        return Ok(LearningLedger::default());
    }
    if version != Some(u64::from(FORMAT_VERSION)) {
        return Err("Unsupported learning format version".to_owned());
    }
    let mut ledger = LearningLedger::default();
    for (key, value) in file.get("records").and_then(Value::as_object).into_iter().flatten() {
        let record = record(value)?;
        if *key != record.key {
            return Err("Learning record key does not match its value".to_owned());
        }
        ledger.records.insert(key.clone(), record);
    }
    Ok(ledger)
}

fn record(value: &Value) -> Result<LearningRecord, String> {
    if value.is_null() {
        return Err("Learning record must not be null".to_owned());
    }
    let text = |name: &str| value.get(name).and_then(Value::as_str).map(str::to_owned);
    let (Some(key), Some(gate), Some(rule), Some(summary), Some(state), Some(first_seen), Some(last_seen)) =
        (text("key"), text("gate"), text("rule"), text("summary"), text("state"), text("firstSeen"), text("lastSeen"))
    else {
        return Err("Invalid learning record: missing field".to_owned());
    };
    let occurrences = value.get("occurrences").and_then(Value::as_u64).and_then(|count| u32::try_from(count).ok()).unwrap_or(0);
    let state = LearningState::parse(&state);
    let valid = !key.trim().is_empty()
        && !gate.trim().is_empty()
        && !rule.trim().is_empty()
        && summary.encode_utf16().count() <= MAX_SUMMARY_LENGTH
        && occurrences > 0
        && learning::is_instant(&first_seen)
        && learning::is_instant(&last_seen)
        && last_seen >= first_seen;
    match state.filter(|_| valid) {
        Some(state) => Ok(LearningRecord { key, gate, rule, summary, occurrences, state, first_seen, last_seen, prompted: value.get("prompted").and_then(Value::as_bool).unwrap_or(false) }),
        None => Err("Invalid learning record".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-learning-{label}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_saved_ledger_loads_back() {
        let dir = root("round");
        assert_eq!(JsonLearningStore.load(&dir), Ok(None));
        let record = LearningRecord { key: "ward:a".into(), gate: "ward".into(), rule: "a".into(), summary: "s".into(), occurrences: 2, state: LearningState::Failing, first_seen: "2026-01-01T00:00:00Z".into(), last_seen: "2026-01-02T00:00:00.5Z".into(), prompted: false };
        let ledger = LearningLedger { records: std::iter::once(("ward:a".to_owned(), record)).collect() };
        JsonLearningStore.save(&dir, &ledger).unwrap();
        assert_eq!(JsonLearningStore.load(&dir), Ok(Some(ledger)));
        assert!(fs::read_to_string(dir.join(".ward/learning.json")).unwrap().starts_with("{\"formatVersion\":2,\"records\":{\"ward:a\":{\"key\":\"ward:a\""));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
    }

    #[test]
    fn invalid_stores_are_refused_and_version_one_starts_over() {
        let dir = root("invalid");
        let cases = [
            ("{\"formatVersion\":1}", Ok(Some(LearningLedger::default()))),
            ("{\"formatVersion\":3}", Err("Unsupported learning format version".to_owned())),
            ("{\"formatVersion\":2,\"records\":{\"k\":null}}", Err("Learning record must not be null".to_owned())),
            ("{\"formatVersion\":2,\"records\":{\"k\":{\"key\":\"k\"}}}", Err("Invalid learning record: missing field".to_owned())),
            ("{\"formatVersion\":2,\"records\":{\"x\":{\"key\":\"k\",\"gate\":\"g\",\"rule\":\"r\",\"summary\":\"s\",\"occurrences\":1,\"state\":\"FAILING\",\"firstSeen\":\"2026-01-01T00:00:00Z\",\"lastSeen\":\"2026-01-01T00:00:00Z\"}}}", Err("Learning record key does not match its value".to_owned())),
            ("{\"formatVersion\":2,\"records\":{\"k\":{\"key\":\"k\",\"gate\":\"g\",\"rule\":\"r\",\"summary\":\"s\",\"occurrences\":0,\"state\":\"FAILING\",\"firstSeen\":\"2026-01-01T00:00:00Z\",\"lastSeen\":\"2026-01-01T00:00:00Z\"}}}", Err("Invalid learning record".to_owned())),
        ];
        fs::create_dir_all(dir.join(".ward")).unwrap();
        for (text, expected) in cases {
            fs::write(dir.join(".ward/learning.json"), text).unwrap();
            assert_eq!(JsonLearningStore.load(&dir), expected, "{text}");
        }
        fs::write(dir.join(".ward/learning.json"), "not json").unwrap();
        assert!(JsonLearningStore.load(&dir).unwrap_err().starts_with("Could not read learning store "));
        assert!(system_instant().ends_with('Z'));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
    }
}
