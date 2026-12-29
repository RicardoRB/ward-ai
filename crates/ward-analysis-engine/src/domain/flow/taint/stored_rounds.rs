//! The rounds of summaries of each rule's project-wide pass, kept between runs: a full run writes them, and the check
//! after an edit takes them as the earlier run of `computed_project`, so that it analyses only the methods whose inputs
//! differ. The entries are the state of the last full run, each written over by the next, and are not addressed by what
//! they hold: every input of a summary is compared when they are read, and the rounds name the table of methods they
//! were written with, so that another run's table under the same key leaves them unread. A summary of a round reads the specification (in the key, with the rule and
//! the number of rounds), the method's graph as the rule marks it and what kind of method it is (their digest, with
//! places as they are), the names it names with the methods that have them (`changed_names`), and the summaries of those
//! methods in the round before (`Before`).

use super::graph_digest::{self, BytesDigest};
use super::local::LocalMethod;
use super::project_shared::{MarkedMethods, ProjectShared};
use super::spec::TaintSpec;
use super::summary::{History, MAX_ROUNDS, MethodSummary};
use super::entry::Halves;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use ward_analysis_api::domain::port::AnalysisCache;

/// The number of the format of the entries, raised when what they hold or how changes.
const FORMAT: &str = "2";

/// Where the rounds of one rule are kept, and whether this run writes them or reads them.
pub struct RoundStore<'a> {
    /// The cache of the run.
    pub cache: &'a dyn AnalysisCache,
    /// The digest of bytes.
    pub digest_of: BytesDigest,
    /// The digest of what tells this rule apart: the engine release, the rule with its body and the languages whose
    /// files it reads.
    pub rule: String,
    /// The digest of the engine release and of the languages whose files the rule reads: the rules of one such group
    /// share a table of methods.
    pub group: String,
    /// A full run writes the rounds; a check after an edit reads them.
    pub write: bool,
}

/// One pass of a rule over the store.
#[derive(Clone, Copy)]
pub(super) struct Pass<'s, 'a> {
    pub(super) store: &'s RoundStore<'a>,
    pub(super) at: usize,
}

/// The methods of a full run, by key: what kind each is and the digest of its graph marked for no rule. Rules of one
/// group of files share it.
#[derive(Debug)]
pub(super) struct Table {
    keys: Vec<String>,
    kinds: Vec<u8>,
    digests: Vec<String>,
}

/// The methods of this run with the digests of their graphs, made once for the rules of a group.
#[derive(Debug)]
pub(super) struct Current {
    digests: Vec<String>,
}

/// The stored rounds as the earlier run of this one.
pub(super) struct Earlier {
    pub(super) history: History,
    /// The places, among the methods, of those whose summary can differ from the earlier run's besides what the
    /// summaries of the methods they name decide.
    pub(super) touched: Vec<usize>,
}

/// What a method is besides its graph, as a number.
fn kind_of(method: &LocalMethod) -> u8 {
    u8::from(method.external) | u8::from(method.bare) << 1
}

fn digest_method(method: &LocalMethod, digest_of: BytesDigest) -> String {
    graph_digest::exact(&method.graph, kind_of(method), digest_of)
}

impl Current {
    pub(super) fn of(methods: &MarkedMethods, digest_of: BytesDigest) -> Self {
        Self { digests: methods.methods.values().map(|method| digest_method(method, digest_of)).collect() }
    }
}

/// The digest of the values that `write` hashes.
fn digest_values(digest_of: BytesDigest, write: impl FnOnce(&mut Bytes)) -> String {
    let mut bytes = Bytes::default();
    write(&mut bytes);
    digest_of(&bytes.0)
}

#[derive(Default)]
struct Bytes(Vec<u8>);

impl Hasher for Bytes {
    fn finish(&self) -> u64 {
        self.0.len() as u64
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

impl Pass<'_, '_> {
    /// The key of the rounds of this pass of `spec`, which is the specification as it runs.
    fn key(&self, spec: &TaintSpec, flows: bool) -> String {
        digest_values(self.store.digest_of, |bytes| {
            ("taint-rounds", FORMAT, &self.store.rule, self.at, flows, MAX_ROUNDS).hash(bytes);
            spec.hash_entries(bytes);
        })
    }

    fn table_key(&self) -> String {
        digest_values(self.store.digest_of, |bytes| ("taint-methods", FORMAT, &self.store.group).hash(bytes))
    }

    fn checked_text(&self, body: &str) -> String {
        format!("{}\n{body}", (self.store.digest_of)(body.as_bytes()))
    }

    /// The digest and the JSON of the entry under `key`; none when there is none or it was cut short or altered.
    fn read_json(&self, key: &str) -> Option<(String, Value)> {
        let text = self.store.cache.read(key)?;
        let (digest, body) = text.split_once('\n')?;
        (digest == (self.store.digest_of)(body.as_bytes())).then(|| serde_json::from_str(body).ok()).flatten().map(|found| (digest.to_owned(), found))
    }

    /// The stored table of the group, when it is the one of `id`.
    fn read_table(&self, id: &str) -> Option<Table> {
        self.read_json(&self.table_key()).filter(|(found, _)| found == id).and_then(|(_, found)| Table::of(&found))
    }

    /// Writes the methods of `shared` once for its rules and gives the id of their table.
    fn write_table(&self, shared: &ProjectShared) -> String {
        let methods = shared.methods();
        shared
            .written(|| {
                let current = shared.current(self.store.digest_of);
                let keys: Vec<&String> = methods.methods.keys().collect();
                let kinds: Vec<u8> = methods.methods.values().map(kind_of).collect();
                let body = json!([keys, kinds, current.digests]).to_string();
                let id = (self.store.digest_of)(body.as_bytes());
                self.store.cache.write(&self.table_key(), &self.checked_text(&body));
                id
            })
            .to_owned()
    }

    /// Writes the rounds `history` of `spec`, with the graphs `changed` that the rule marks otherwise.
    pub(super) fn write(&self, shared: &ProjectShared, spec: &TaintSpec, flows: bool, changed: &BTreeMap<usize, LocalMethod>, history: &History) {
        let table = self.write_table(shared);
        let places: HashMap<&str, usize> = shared.methods().methods.keys().enumerate().map(|(at, key)| (key.as_str(), at)).collect();
        let own: Vec<(usize, String)> = changed.iter().map(|(at, method)| (*at, digest_method(method, self.store.digest_of))).collect();
        let nothing: BTreeMap<String, MethodSummary> = BTreeMap::new();
        let mut before = &nothing;
        let mut rounds = Vec::new();
        for round in history {
            let set: Vec<Value> = round.iter().filter(|(key, summary)| before.get(*key) != Some(*summary)).filter_map(|(key, summary)| Some(json!([places.get(key.as_str())?, written(summary)]))).collect();
            let gone: Vec<usize> = before.keys().filter(|key| !round.contains_key(*key)).filter_map(|key| places.get(key.as_str()).copied()).collect();
            rounds.push(json!([set, gone]));
            before = round;
        }
        let text = self.checked_text(&json!([table, own, rounds]).to_string());
        log::debug!("event=taint-rounds outcome=written pass={} methods={} bytes={}", self.at, places.len(), text.len());
        self.store.cache.write(&self.key(spec, flows), &text);
    }

    /// The stored rounds of `spec` as the earlier run of these methods, whose graphs the rule marks as `changed` says;
    /// none, with why, when there are none that can be read.
    pub(super) fn read(&self, shared: &ProjectShared, spec: &TaintSpec, flows: bool, changed: &BTreeMap<usize, LocalMethod>) -> Option<Earlier> {
        let found = self.read_stored(shared, spec, flows, changed);
        match &found {
            Some(earlier) => log::debug!("event=taint-rounds outcome=reused pass={} touched={} methods={}", self.at, earlier.touched.len(), shared.methods().methods.len()),
            None => log::debug!("event=taint-rounds outcome=ignored pass={}", self.at),
        }
        found
    }

    fn read_stored(&self, shared: &ProjectShared, spec: &TaintSpec, flows: bool, changed: &BTreeMap<usize, LocalMethod>) -> Option<Earlier> {
        let (_, entry) = self.read_json(&self.key(spec, flows))?;
        let [id, own, rounds] = entry.as_array()?.as_slice() else { return None };
        let table = shared.table(id.as_str()?, || self.read_table(id.as_str()?))?;
        let own = own_digests(own)?;
        let methods = shared.methods();
        let current = shared.current(self.store.digest_of);
        let places: HashMap<&str, usize> = methods.methods.keys().enumerate().map(|(at, key)| (key.as_str(), at)).collect();
        // the place now of each method of the table
        let now: Vec<Option<usize>> = table.keys.iter().map(|key| places.get(key.as_str()).copied()).collect();
        let mut before: Vec<Option<&str>> = vec![None; methods.methods.len()];
        for (old, at) in now.iter().enumerate() {
            if let Some(at) = at {
                before[*at] = Some(own.get(&old).copied().unwrap_or(&table.digests[old]));
            }
        }
        let changed_digests: BTreeMap<usize, String> = changed.iter().map(|(at, method)| (*at, digest_method(method, self.store.digest_of))).collect();
        let mut touched: BTreeSet<usize> = (0..before.len()).filter(|at| before[*at] != Some(changed_digests.get(at).unwrap_or(&current.digests[*at]).as_str())).collect();
        for name in changed_names(&table, methods.methods.iter().map(|(key, method)| (key.as_str(), kind_of(method)))) {
            touched.extend(methods.users.of_name(&name));
        }
        let history = history_of(rounds, &table, &places)?;
        Some(Earlier { history, touched: touched.into_iter().collect() })
    }
}

impl Table {
    fn of(found: &Value) -> Option<Self> {
        let [keys, kinds, digests] = found.as_array()?.as_slice() else { return None };
        let keys = strings(keys)?;
        let kinds: Vec<u8> = kinds.as_array()?.iter().map(|kind| u8::try_from(kind.as_u64()?).ok()).collect::<Option<_>>()?;
        let digests = strings(digests)?;
        (keys.len() == kinds.len() && keys.len() == digests.len()).then_some(Self { keys, kinds, digests })
    }
}

/// The names whose methods are not the ones they were: one was added, removed or is another kind of method. A method
/// that names one reads another set of entries, whatever its summaries are.
fn changed_names<'a>(table: &'a Table, methods: impl Iterator<Item = (&'a str, u8)>) -> BTreeSet<String> {
    let before: BTreeSet<(&str, u8)> = table.keys.iter().map(String::as_str).zip(table.kinds.iter().copied()).collect();
    let now: BTreeSet<(&str, u8)> = methods.collect();
    before.symmetric_difference(&now).map(|(key, _)| name_of(key).to_owned()).collect()
}

/// The name in a method key, `owner#name/arity` or `name/arity`.
fn name_of(key: &str) -> &str {
    let named = key.rsplit_once('/').map_or(key, |(named, _)| named);
    named.rsplit_once('#').map_or(named, |(_, name)| name)
}

fn own_digests(own: &Value) -> Option<BTreeMap<usize, &str>> {
    own.as_array()?.iter().map(|found| Some((index(found.get(0)?)?, found.get(1)?.as_str()?))).collect()
}

/// The summaries after each stored round, of the methods that are still there.
fn history_of(rounds: &Value, table: &Table, places: &HashMap<&str, usize>) -> Option<History> {
    let kept = |place: &Value| Some(index(place).and_then(|at| table.keys.get(at))?.as_str());
    let mut round_summaries: BTreeMap<String, MethodSummary> = BTreeMap::new();
    let mut history = History::new();
    for round in rounds.as_array()? {
        let [set, gone] = round.as_array()?.as_slice() else { return None };
        for found in set.as_array()? {
            let key = kept(found.get(0)?)?;
            if places.contains_key(key) {
                round_summaries.insert(key.to_owned(), read_summary(found.get(1)?)?);
            }
        }
        for place in gone.as_array()? {
            round_summaries.remove(kept(place)?);
        }
        history.push(round_summaries.clone());
    }
    (history.len() <= MAX_ROUNDS).then_some(history)
}

fn index(value: &Value) -> Option<usize> {
    usize::try_from(value.as_u64()?).ok()
}

fn strings(value: &Value) -> Option<Vec<String>> {
    value.as_array()?.iter().map(|text| text.as_str().map(str::to_owned)).collect()
}

fn indexes(value: &Value) -> Option<BTreeSet<usize>> {
    value.as_array()?.iter().map(index).collect()
}

const HALVES: [Halves; 4] = [Halves::Both, Halves::ErrorOnly, Halves::SuccessOnly, Halves::Neither];

fn written(summary: &MethodSummary) -> Value {
    let MethodSummary { returns_taint, halves, sink_parameters, clean_result, validated, return_assumptions, sink_assumptions } = summary;
    let halves = HALVES.iter().position(|found| found == halves);
    json!([returns_taint, halves, sink_parameters, clean_result, validated, return_assumptions, sink_assumptions])
}

fn read_summary(value: &Value) -> Option<MethodSummary> {
    let [returns_taint, halves, sink_parameters, clean_result, validated, return_assumptions, sink_assumptions] = value.as_array()?.as_slice() else { return None };
    Some(MethodSummary {
        returns_taint: returns_taint.as_bool()?,
        halves: *HALVES.get(index(halves)?)?,
        sink_parameters: indexes(sink_parameters)?,
        clean_result: clean_result.as_bool()?,
        validated: validated.as_object()?.iter().map(|(what, parameters)| Some((what.clone(), indexes(parameters)?))).collect::<Option<_>>()?,
        return_assumptions: strings(return_assumptions)?,
        sink_assumptions: strings(sink_assumptions)?,
    })
}

/// The tables read and written for one group of files.
#[derive(Debug, Default)]
pub(super) struct Kept {
    current: std::sync::OnceLock<Current>,
    written: std::sync::OnceLock<String>,
    read: std::sync::Mutex<BTreeMap<String, Option<Arc<Table>>>>,
}

impl ProjectShared {
    fn current(&self, digest_of: BytesDigest) -> &Current {
        self.kept().current.get_or_init(|| Current::of(self.methods(), digest_of))
    }

    fn written(&self, write: impl FnOnce() -> String) -> &str {
        self.kept().written.get_or_init(write)
    }

    fn table(&self, id: &str, read: impl FnOnce() -> Option<Table>) -> Option<Arc<Table>> {
        let mut held = self.kept().read.lock().ok()?;
        held.entry(id.to_owned()).or_insert_with(|| read().map(Arc::new)).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{Table, changed_names, name_of, read_summary, written};
    use crate::domain::flow::taint::entry::Halves;
    use crate::domain::flow::taint::summary::MethodSummary;

    #[test]
    fn the_name_of_a_method_key_is_between_its_owner_and_its_arity() {
        for (key, name) in [("shop.Steps#outer/1", "outer"), ("src/m0#fetch/2", "fetch"), ("wanted/0", "wanted"), ("a/b$#c/3", "c")] {
            assert_eq!(name_of(key), name, "{key}");
        }
    }

    #[test]
    fn a_stored_summary_is_read_back_as_it_was_written() {
        let summary = MethodSummary {
            returns_taint: true,
            sink_parameters: [0, 2].into(),
            clean_result: true,
            validated: [("path".to_owned(), [1].into())].into(),
            return_assumptions: vec!["a".to_owned()],
            sink_assumptions: vec!["b".to_owned()],
            halves: Halves::ErrorOnly,
        };
        assert_eq!(read_summary(&written(&summary)), Some(summary));
        assert_eq!(read_summary(&serde_json::json!([true])), None);
    }

    #[test]
    fn a_name_changes_when_a_method_of_it_is_added_removed_or_becomes_another_kind() {
        let keys = ["A#kept/1", "A#removed/1", "A#turned/0", "B#kept/1"];
        let table = Table { keys: keys.map(str::to_owned).into(), kinds: vec![1; 4], digests: vec![String::new(); 4] };
        let now = [("A#kept/1", 1), ("A#turned/0", 3), ("B#kept/1", 1), ("C#added/2", 1)];
        let changed = changed_names(&table, now.into_iter());
        assert_eq!(changed.iter().map(String::as_str).collect::<Vec<_>>(), ["added", "removed", "turned"]);
        assert!(changed_names(&table, keys.into_iter().map(|key| (key, 1))).is_empty());
    }
}
