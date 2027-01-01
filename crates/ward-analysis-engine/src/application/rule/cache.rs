//! The result cache of a run: the outcome of a unit, keyed by what the outcome depends on.
use super::collector::RuleRunCollector;
use crate::domain::rule::{RuleDefinition, RuleExecutionError, RuleRunResult};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisSeverity, Certainty, Confidence, FindingDetail, FlowStep, SourceUnit, Span};
use ward_analysis_api::domain::port::AnalysisCache;

/// A run and how many units were analysed or read from the cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedRun {
    /// The result, identical to an uncached run.
    pub result: RuleRunResult,
    /// The units analysed in this run.
    pub analyzed: usize,
    /// The units whose outcome came from the cache.
    pub cached: usize,
    /// The rules of the run that run only over the whole project and so wait for the full check,
    /// by id; none in a full run.
    pub waiting: BTreeSet<String>,
}

/// Joins `parts` so that no two lists of parts give the same text: each is preceded by its length.
pub(super) fn digest(parts: &[&str]) -> String {
    let joined: String = parts
        .iter()
        .map(|part| format!("{}:{part};", part.chars().count()))
        .collect();
    sha256(&joined)
}

/// The digest of the rules of a run: id, severity and body of each, in order.
pub(super) fn rules_digest(rules: &[RuleDefinition]) -> String {
    let parts: Vec<String> = rules
        .iter()
        .map(|rule| digest(&[rule.id(), severity_key(rule.severity()), rule.body()]))
        .collect();
    digest(&parts.iter().map(String::as_str).collect::<Vec<_>>())
}

/// The key of a unit: the engine version, the rules, the path, language and text of the unit, and
/// the digest of the files it reads (empty when it reads none).
pub(super) fn unit_key(version: &str, rules: &str, unit: &SourceUnit, related: &str) -> String {
    let language = format!("{:?}", unit.language());
    digest(&[version, rules, unit.path(), &language, &sha256(unit.text()), related])
}

/// The key of the entry that holds the summaries the project checks keep of one file: the engine
/// version, the language, path and text of the file, and the identity of each summary it holds
/// (see [`summary_identity`]). The path, because a frontend reads it: one text is two trees in a
/// `.ts` and a `.tsx` file.
pub(super) fn summary_key(release: &str, identities: &[String], unit: &SourceUnit) -> String {
    let language = format!("{:?}", unit.language());
    let text = sha256(unit.text());
    let mut parts = vec!["project-summary", release, &language, unit.path(), &text];
    parts.extend(identities.iter().map(String::as_str));
    digest(&parts)
}

/// What identifies a summary: the name that the checks of `shared` summaries give it, else the id
/// and body of the rule that reads it.
pub(super) fn summary_identity(shared: Option<&str>, rule: &RuleDefinition) -> String {
    match shared {
        Some(name) => digest(&["shared", name]),
        None => digest(&["rule", rule.id(), rule.body()]),
    }
}

/// The text of an entry of several summaries: each after its length in bytes, under the digest of
/// [`encode_summary`].
pub(super) fn encode_summaries(summaries: &[String]) -> String {
    let framed: String = summaries.iter().map(|summary| format!("{}:{summary}", summary.len())).collect();
    encode_summary(&framed)
}

/// The summaries of an entry; none when the entry was cut short or altered.
pub(super) fn decode_summaries(entry: &str) -> Option<Vec<&str>> {
    let mut rest = decode_summary(entry)?;
    let mut summaries = Vec::new();
    while !rest.is_empty() {
        let (length, after) = rest.split_once(':')?;
        let length = length.parse().ok()?;
        summaries.push(after.get(..length)?);
        rest = after.get(length..)?;
    }
    Some(summaries)
}

/// The text of a summary entry: the digest of the summary on a line of its own, then the summary.
pub(super) fn encode_summary(summary: &str) -> String {
    format!("{}\n{summary}", sha256(summary))
}

/// The summary of an entry; none when the entry was cut short or altered.
pub(super) fn decode_summary(entry: &str) -> Option<&str> {
    let (digest, summary) = entry.split_once('\n')?;
    (digest == sha256(summary)).then_some(summary)
}

/// The key of a whole-project stage: the engine version, the stage name, the rules each of its
/// passes runs, the path, language and text digest of every unit, and `extra`, the digest of what
/// else the stage reads (manifests, build files, architecture settings).
pub(super) fn stage_key(version: &str, stage: &str, rule_sets: &[&[RuleDefinition]], units: &[SourceUnit], extra: &str) -> String {
    let rules: Vec<String> = rule_sets.iter().map(|rules| rules_digest(rules)).collect();
    let files: Vec<String> = units.iter().map(|unit| digest(&[unit.path(), &format!("{:?}", unit.language()), &sha256(unit.text())])).collect();
    let all = |parts: &[String]| digest(&parts.iter().map(String::as_str).collect::<Vec<_>>());
    digest(&[version, stage, &all(&rules), &all(&files), extra])
}

/// The key of the entry that lists the unit keys of a whole run: the engine version, the rules,
/// `extra` (what the run reads besides the units: manifests, project files, build layout) and the
/// path, language, text and type facts digest of every unit. These are all that the key of any unit
/// is derived from, so the same run key always lists the same unit keys, and a run that finds every
/// one of them reads its outcomes without parsing a file or building a graph (#1300).
pub(super) fn run_key(version: &str, rules: &str, extra: &str, units: &[SourceUnit], facts: &BTreeMap<&str, String>) -> String {
    let files: Vec<String> = units
        .iter()
        .map(|unit| {
            let language = format!("{:?}", unit.language());
            let read = facts.get(unit.path()).map_or("", String::as_str);
            digest(&[unit.path(), &language, &sha256(unit.text()), read])
        })
        .collect();
    let all = digest(&files.iter().map(String::as_str).collect::<Vec<_>>());
    digest(&["run", version, rules, extra, &all])
}

/// The text of a run entry: the key each unit's outcome is under, by path.
pub(super) fn encode_run(keys: &BTreeMap<&str, String>) -> String {
    Value::Object(keys.iter().map(|(path, key)| ((*path).to_owned(), Value::String(key.clone()))).collect()).to_string()
}

/// The name, which no file has, that a run entry keeps the record of its outside reads under.
pub(super) const OUTSIDE: &str = "";

/// The record of outside reads of a run entry, when it has one.
pub(super) fn outside_record(text: &str) -> Option<String> {
    serde_json::from_str::<Value>(text).ok()?.get(OUTSIDE)?.as_str().map(str::to_owned)
}

/// The key of each of `units`, in order, from a run entry; none when the entry does not parse or
/// misses a unit.
pub(super) fn decode_run(text: &str, units: &[SourceUnit]) -> Option<Vec<String>> {
    let value: Value = serde_json::from_str(text).ok()?;
    let keys = value.as_object()?;
    units.iter().map(|unit| keys.get(unit.path())?.as_str().map(str::to_owned)).collect()
}

/// The outcome cached under `key`; none when it is missing or does not parse.
pub(super) fn read(cache: &dyn AnalysisCache, key: &str) -> Option<RuleRunCollector> {
    cache.read(key).and_then(|text| decode(&text))
}

/// The entry under the key of a unit whose checks read the trees of related files: its outcome
/// is under [`trees_key`]. It holds no findings, so it never reads as an outcome.
const READS_TREES: &str = r#"{"reads-trees":true}"#;

/// The key of the outcome of a unit that reads trees: its key `unit` and the digest of the trees
/// it may read. The entry under `unit` stays as it is, so the outcomes of earlier trees stay
/// readable when an edit is undone.
fn trees_key(unit: &str, trees: &str) -> String {
    digest(&["reads-trees", unit, trees])
}

/// Whether `cache` has the outcome of the unit whose key is `key`; `trees` is the digest of the
/// trees the unit may read, asked only when the unit reads them.
pub(super) fn holds(cache: &dyn AnalysisCache, key: &str, trees: impl FnOnce() -> Option<String>) -> bool {
    match cache.read(key) {
        Some(entry) if entry == READS_TREES => trees().is_some_and(|trees| cache.contains(&trees_key(key, &trees))),
        entry => entry.is_some(),
    }
}

/// The cached outcome of the unit whose key is `key`, with the key it is under: `key`, else
/// [`trees_key`] of it and the digest `trees` gives.
pub(super) fn cached_unit(cache: &dyn AnalysisCache, key: &str, trees: impl FnOnce() -> Option<String>) -> Option<(RuleRunCollector, String)> {
    let found = match cache.read(key) {
        Some(entry) if entry == READS_TREES => trees().map(|trees| trees_key(key, &trees)).and_then(|at| read(cache, &at).map(|run| (run, at))),
        entry => entry.and_then(|text| decode(&text)).map(|run| (run, key.to_owned())),
    };
    if found.is_some() {
        log::trace!("event=cache-hit");
    }
    found
}

/// [`through`] for a unit, whose `analyse` also says whether it read the trees of related files;
/// with the key the outcome is under: `key`, else [`trees_key`] of it and `trees`. Whether a unit
/// asks for its first tree depends only on what `key` holds, so one `key` always leads to the
/// same kind of entry.
pub(super) fn through_unit(
    cache: &dyn AnalysisCache,
    key: &str,
    trees: impl Fn() -> Option<String>,
    analyse: impl FnOnce() -> (RuleRunCollector, bool),
) -> ((RuleRunCollector, bool), String) {
    let of_trees = || trees().map(|trees| trees_key(key, &trees));
    if let Some((run, at)) = cached_unit(cache, key, &trees) {
        return ((run, true), at);
    }
    log::trace!("event=cache-miss");
    let (run, read_trees) = analyse();
    let at = if read_trees { of_trees() } else { Some(key.to_owned()) };
    // Tests and verify mode fail on a unit that read a tree which no entry can hold.
    #[cfg(any(test, feature = "verify-shared"))]
    assert!(at.is_some(), "read keys: a unit read a tree that its cache entry cannot hold");
    let Some(at) = at else {
        log::debug!("event=outcome-not-cached reason=unkeyed-trees");
        return ((run, false), key.to_owned());
    };
    if let Some(text) = encode(&run) {
        if read_trees {
            cache.write(key, READS_TREES);
        }
        cache.write(&at, &text);
    }
    ((run, false), at)
}

/// The outcome for `key`: the cached one, else `analyse`, which is written for the next run.
/// The flag says whether the cache supplied it.
pub(super) fn through(
    cache: &dyn AnalysisCache,
    key: &str,
    analyse: impl FnOnce() -> RuleRunCollector,
) -> (RuleRunCollector, bool) {
    if let Some(run) = cache.read(key).and_then(|text| decode(&text)) {
        log::trace!("event=cache-hit");
        return (run, true);
    }
    log::trace!("event=cache-miss");
    let run = analyse();
    if let Some(text) = encode(&run) {
        cache.write(key, &text);
    }
    (run, false)
}

const fn severity_key(severity: AnalysisSeverity) -> &'static str {
    match severity {
        AnalysisSeverity::Error => "error",
        AnalysisSeverity::Warning => "warning",
        AnalysisSeverity::Note => "note",
    }
}

fn severity_of(key: &str) -> Option<AnalysisSeverity> {
    [
        AnalysisSeverity::Error,
        AnalysisSeverity::Warning,
        AnalysisSeverity::Note,
    ]
    .into_iter()
    .find(|severity| severity_key(*severity) == key)
}

/// Text for a run, or none when a frontend panicked while it was made: it is made again next time.
fn encode(run: &RuleRunCollector) -> Option<String> {
    if run.panicked {
        return None;
    }
    let findings: Vec<Value> = run.findings.iter().map(encode_finding).collect();
    let errors: Vec<Value> = run.errors.iter().map(encode_error).collect();
    Some(json!({ "findings": findings, "errors": errors }).to_string())
}

fn encode_finding(finding: &AnalysisFinding) -> Value {
    json!({
        "rule": finding.rule_id(),
        "severity": severity_key(finding.severity()),
        "message": finding.message(),
        "file": finding.file(),
        "line": finding.line(),
        "column": finding.column(),
        "path": finding.path().iter().map(encode_step).collect::<Vec<_>>(),
        "confidence": finding.confidence().map(Confidence::key),
        "assumptions": finding.assumptions(),
        "certainty": finding.certainty().key(),
        "target-needed": finding.target_needed(),
        "test-code": finding.is_test_code(),
    })
}

fn encode_step(step: &FlowStep) -> Value {
    let span = &step.span;
    json!({
        "span": [span.start_line(), span.start_column(), span.end_line(), span.end_column(), span.start_offset(), span.end_offset()],
        "message": step.message,
        "file": step.file,
    })
}

fn encode_error(error: &RuleExecutionError) -> Value {
    json!({ "rule": error.rule_id, "path": error.path, "reason": error.reason })
}

fn decode(text: &str) -> Option<RuleRunCollector> {
    let value: Value = serde_json::from_str(text).ok()?;
    let mut run = RuleRunCollector::default();
    for item in value.get("findings")?.as_array()? {
        run.findings.push(decode_finding(item)?);
    }
    for item in value.get("errors")?.as_array()? {
        run.errors.push(decode_error(item)?);
    }
    Some(run)
}

fn text_of(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.as_str().map(str::to_owned)
}

fn number_of(value: &Value, key: &str) -> Option<usize> {
    value
        .get(key)?
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
}

fn decode_finding(item: &Value) -> Option<AnalysisFinding> {
    let detail = FindingDetail {
        rule_id: text_of(item, "rule")?,
        severity: severity_of(&text_of(item, "severity")?)?,
        message: text_of(item, "message")?,
    };
    let position = number_of(item, "line").zip(number_of(item, "column"));
    let path = item.get("path")?.as_array()?.iter().map(decode_step).collect::<Option<Vec<_>>>()?;
    let confidence = match item.get("confidence")? {
        Value::Null => None,
        key => Some(Confidence::by_key(key.as_str()?)?),
    };
    let assumptions = item.get("assumptions")?.as_array()?.iter().map(|text| text.as_str().map(str::to_owned)).collect::<Option<Vec<_>>>()?;
    let certainty = Certainty::by_key(&text_of(item, "certainty")?)?;
    let target_needed = item.get("target-needed").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
    let test_code = item.get("test-code").and_then(Value::as_bool).unwrap_or(false);
    AnalysisFinding::new(detail, text_of(item, "file"), position).ok().map(|finding| finding.with_flow(path, confidence, assumptions).with_certainty(certainty).with_target_needed(target_needed).with_test_code(test_code))
}

fn decode_step(item: &Value) -> Option<FlowStep> {
    let at: Vec<usize> = item.get("span")?.as_array()?.iter().map(|n| n.as_u64().and_then(|n| usize::try_from(n).ok())).collect::<Option<_>>()?;
    let [start_line, start_column, end_line, end_column, start_offset, end_offset] = at[..] else {
        return None;
    };
    Some(FlowStep {
        span: Span::new(start_line, start_column, end_line, end_column, start_offset, end_offset).ok()?,
        message: text_of(item, "message")?,
        file: text_of(item, "file"),
    })
}

fn decode_error(item: &Value) -> Option<RuleExecutionError> {
    Some(RuleExecutionError {
        rule_id: text_of(item, "rule"),
        path: text_of(item, "path"),
        reason: text_of(item, "reason")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// Every record at or above trace, as level and message; tests in parallel add theirs too.
    struct Capture(Mutex<Vec<(log::Level, String)>>);

    impl log::Log for Capture {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, record: &log::Record) {
            self.0.lock().expect("capture").push((record.level(), record.args().to_string()));
        }
        fn flush(&self) {}
    }

    static CAPTURE: Capture = Capture(Mutex::new(Vec::new()));

    #[derive(Default)]
    struct Memory(Mutex<HashMap<String, String>>);

    impl AnalysisCache for Memory {
        fn read(&self, key: &str) -> Option<String> {
            self.0.lock().expect("memory").get(key).cloned()
        }
        fn write(&self, key: &str, value: &str) {
            self.0.lock().expect("memory").insert(key.to_owned(), value.to_owned());
        }
    }

    #[test]
    fn a_finding_with_a_flow_path_and_a_test_code_mark_is_cached_and_read_back_whole() {
        let span = Span::new(3, 5, 3, 12, 40, 47).expect("span");
        let step = |message: &str, file: Option<&str>| FlowStep { span, message: message.to_owned(), file: file.map(str::to_owned) };
        let detail = FindingDetail { rule_id: "ward:java/sql-injection".to_owned(), severity: AnalysisSeverity::Error, message: "tainted".to_owned() };
        let finding = AnalysisFinding::new(detail, Some("A.java".to_owned()), Some((3, 5)))
            .expect("finding")
            .with_flow(vec![step("source", Some("B.java")), step("sink", None)], Some(Confidence::Possible), vec!["a guess".to_owned()])
            .with_certainty(Certainty::Low)
            .with_target_needed(310)
            .with_test_code(true);
        let mut run = RuleRunCollector::default();
        run.findings.push(finding.clone());
        let cache = Memory::default();
        let (_, first) = through(&cache, "k", || run.clone());
        let (again, second) = through(&cache, "k", RuleRunCollector::default);
        assert_eq!((first, second), (false, true), "the second run reads the cache");
        assert_eq!(again.findings, [finding]);
    }

    fn finding_run(message: &str) -> RuleRunCollector {
        let detail = FindingDetail { rule_id: "ward:typescript/dom-xss".to_owned(), severity: AnalysisSeverity::Error, message: message.to_owned() };
        let mut run = RuleRunCollector::default();
        run.findings.push(AnalysisFinding::new(detail, Some("page.ts".to_owned()), Some((1, 1))).expect("finding"));
        run
    }

    /// Runs the unit keyed `k` over `cache`, with the trees `trees`, whose analysis would give
    /// `message` and reads trees; the message of the outcome, whether it was cached, and its key.
    fn unit_of(cache: &Memory, trees: &str, message: &str) -> (String, bool, String) {
        let ((run, hit), at) = through_unit(cache, "k", || Some(trees.to_owned()), || (finding_run(message), true));
        (run.findings[0].message().to_owned(), hit, at)
    }

    #[test]
    fn the_outcome_of_a_unit_that_reads_trees_is_kept_for_each_digest_of_them() {
        let cache = Memory::default();
        let (_, first, one) = unit_of(&cache, "one", "first");
        assert!(!first);
        assert_ne!(one, "k");
        assert_eq!(cache.read("k").as_deref(), Some(READS_TREES), "the key of the unit only says that it reads trees");
        assert!(holds(&cache, "k", || Some("one".to_owned())));
        assert!(!holds(&cache, "k", || Some("two".to_owned())), "the trees changed");
        assert_eq!(unit_of(&cache, "two", "second").0, "second");
        assert_eq!(unit_of(&cache, "one", "unused"), ("first".to_owned(), true, one), "an undone edit reads its outcome again");
        assert_eq!(unit_of(&cache, "two", "unused").0, "second");
    }

    #[test]
    fn a_unit_that_reads_no_tree_keeps_its_outcome_under_its_key_and_asks_for_no_digest() {
        let cache = Memory::default();
        let unasked = || -> Option<String> { panic!("no tree digest is needed") };
        let (_, at) = through_unit(&cache, "k", unasked, || (finding_run("own"), false));
        assert_eq!(at, "k");
        let ((run, hit), at) = through_unit(&cache, "k", unasked, || panic!("cached"));
        assert_eq!((run.findings[0].message(), hit, at.as_str()), ("own", true, "k"));
        assert!(holds(&cache, "k", unasked));
    }

    #[test]
    fn an_entry_that_is_no_outcome_and_no_mark_is_analysed_again() {
        for entry in ["", "{}", "{\"reads-trees\":false}", "{\"findings\":[", "not json"] {
            let cache = Memory::default();
            cache.write("k", entry);
            let ((run, hit), at) = through_unit(&cache, "k", || Some("one".to_owned()), || (finding_run("again"), false));
            assert_eq!((run.findings[0].message(), hit, at.as_str()), ("again", false, "k"), "{entry:?}");
        }
        let cache = Memory::default();
        cache.write("k", READS_TREES);
        assert!(!holds(&cache, "k", || Some("one".to_owned())), "the outcome of these trees is missing");
        assert!(!unit_of(&cache, "one", "analysed").1);
        cache.write(&trees_key("k", "one"), "not json");
        assert_eq!(unit_of(&cache, "one", "repaired").0, "repaired");
    }

    #[test]
    #[should_panic(expected = "its cache entry cannot hold")]
    fn an_outcome_that_read_a_tree_without_a_digest_is_refused() {
        let _ = through_unit(&Memory::default(), "k", || None, || (RuleRunCollector::default(), true));
    }

    #[test]
    fn a_summary_entry_that_is_cut_short_or_altered_gives_no_summary() {
        let entry = encode_summary("a summary\nof two lines");
        assert_eq!(decode_summary(&entry), Some("a summary\nof two lines"));
        assert_eq!(decode_summary(&entry[..entry.len() - 1]), None);
        assert_eq!(decode_summary(&entry.replace("two", "ten")), None);
        assert_eq!(decode_summary("no digest"), None);
        assert_eq!(decode_summary(""), None);
    }

    /// #994: per-file cache lines stay below the debug level of `--verbose`, at trace.
    #[test]
    fn per_file_cache_lines_log_at_trace_not_debug() {
        log::set_logger(&CAPTURE).expect("one logger per test binary");
        log::set_max_level(log::LevelFilter::Trace);
        let cache = Memory::default();
        for key in ["a", "b", "c", "a", "b"] {
            through(&cache, key, RuleRunCollector::default);
        }
        let records = CAPTURE.0.lock().expect("capture");
        let per_file = |level: log::Level| records.iter().filter(|(at, text)| *at == level && (text == "event=cache-hit" || text == "event=cache-miss")).count();
        assert_eq!((per_file(log::Level::Debug), per_file(log::Level::Trace) >= 5), (0, true));
    }
}
