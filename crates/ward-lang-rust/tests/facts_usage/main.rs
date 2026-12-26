//! The notes of how a value is used (#1279, #1291): which `.clone()`, collection, cast, lock and
//! imported trait the compiler's facts mark, read back from the facts of snippet projects. The
//! snippets of one test are the files of one project, so the analyzer loads the standard library
//! once for all of them.
#[path = "../fact_project/mod.rs"]
mod fact_project;

use fact_project::project;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::Span;
use ward_analysis_api::domain::types::FactKind;

const NOTE_PREFIXES: [&str; 3] = ["usage:", "borrow:", "receiver:"];
/// The branches of the `if` chain of one test.
const BRANCHES: usize = 3;
/// The deepest chain of macros the analysis follows, and one more.
const REACHED_DEPTH: usize = 6;
const TOO_DEEP: usize = 7;
const CLONE: &str = "usage:redundant-clone";
const ITER_CLONED: &str = "usage:redundant-iter-cloned";
const NEVER_READ: &str = "usage:collection-never-read";
const TYPE_CAST: &str = "usage:needless-type-cast";
const WRITE_LOCK: &str = "usage:readonly-write-lock";
const TRAIT_NAME: &str = "usage:unused-trait-name";
const NEEDLESS_BORROW: &str = "borrow:needless";
const SHARED_RECEIVER: &str = "receiver:shared";

/// The notes of the bytes `start..end` of `src/lib.rs` in a project of `files`.
fn notes_between(files: &[(&str, &str)], start: usize, end: usize) -> Vec<String> {
    let (units, facts) = project(files);
    let unit = units.iter().find(|unit| unit.path() == "src/lib.rs").expect("file");
    let span = Span::from_byte_range(unit.text(), start..end).expect("span");
    let known = facts.facts_of(unit, &[span], &BTreeSet::from([FactKind::Type]));
    known.at(&span).annotations.iter().filter(|note| NOTE_PREFIXES.iter().any(|prefix| note.starts_with(prefix))).cloned().collect()
}

/// The notes of `inner`, found in the `nth` `context` of `src/lib.rs` of a project of `files`.
fn notes_in(files: &[(&str, &str)], context: &str, nth: usize, inner: &str) -> Vec<String> {
    let source = files.iter().find(|(path, _)| *path == "src/lib.rs").expect("file").1;
    let outer = source.match_indices(context).nth(nth).unwrap_or_else(|| panic!("`{context}` is not in the source")).0;
    let start = outer + context.find(inner).unwrap_or_else(|| panic!("`{inner}` is not in `{context}`"));
    notes_between(files, start, start + inner.len())
}

/// What a case expects of the note at its place.
enum Want {
    Has(bool),
    Count(usize),
}

struct Case {
    source: String,
    start: usize,
    end: usize,
    note: &'static str,
    want: Want,
}

/// The cases of one test: each snippet is a file of one project, and the facts of all are read
/// together by `run`.
#[derive(Default)]
struct Batch {
    cases: Vec<Case>,
}

impl Batch {
    fn new() -> Self {
        Self::default()
    }

    fn add(&mut self, source: &str, context: &str, nth: usize, inner: &str, note: &'static str, want: Want) {
        let outer = source.match_indices(context).nth(nth).unwrap_or_else(|| panic!("`{context}` is not in `{source}`")).0;
        let start = outer + context.find(inner).unwrap_or_else(|| panic!("`{inner}` is not in `{context}`"));
        self.cases.push(Case { source: source.to_owned(), start, end: start + inner.len(), note, want });
    }

    fn yes(&mut self, source: &str, snippet: &str, note: &'static str) {
        self.yes_nth(source, snippet, 0, note);
    }

    fn no(&mut self, source: &str, snippet: &str, note: &'static str) {
        self.add(source, snippet, 0, snippet, note, Want::Has(false));
    }

    /// The `nth` `snippet` has the note. A clone of a local has it twice: the walk over the syntax
    /// and the flow of the function each find it.
    fn yes_nth(&mut self, source: &str, snippet: &str, nth: usize, note: &'static str) {
        let want = if note == CLONE { Want::Count(2) } else { Want::Has(true) };
        self.add(source, snippet, nth, snippet, note, want);
    }

    fn no_nth(&mut self, source: &str, snippet: &str, nth: usize, note: &'static str) {
        self.add(source, snippet, nth, snippet, note, Want::Has(false));
    }

    fn yes_in(&mut self, source: &str, context: &str, inner: &str, note: &'static str) {
        self.add(source, context, 0, inner, note, Want::Has(true));
    }

    fn no_in(&mut self, source: &str, context: &str, inner: &str, note: &'static str) {
        self.add(source, context, 0, inner, note, Want::Has(false));
    }

    fn count(&mut self, source: &str, snippet: &str, note: &'static str, times: usize) {
        self.add(source, snippet, 0, snippet, note, Want::Count(times));
    }
}

/// The cases of the notes of one kind, written from the code that holds them.
impl Batch {
    /// The binding `v` of `let mut v` is a collection that is never read.
    fn collection(&mut self, source: &str, never_read: bool) {
        self.add(source, "let mut v", 0, "v", NEVER_READ, Want::Has(never_read));
    }

    /// The same for a map of vectors that `statement` writes through its entry.
    fn entry_slot(&mut self, statement: &str, never_read: bool) {
        self.collection(&format!("{COLLECTION_USES}pub fn f() {{ let mut v = HashMap::<u8, Vec<u8>>::new(); {statement} }}"), never_read);
    }

    /// `l.write()` in a function that has `body`.
    fn lock(&mut self, body: &str, noted: bool) {
        let source = format!("use std::sync::RwLock;\npub fn f(l: &RwLock<Vec<u8>>) -> usize {{ {body} }}");
        let call = if body.contains("l.write()") { "l.write()" } else { "l.read()" };
        self.add(&source, call, 0, call, WRITE_LOCK, Want::Has(noted));
    }

    /// The binding `n` of the `statement`, cast.
    fn cast(&mut self, statement: &str, needless: bool) {
        let source = format!("pub fn f() -> u128 {{ {statement} }}");
        self.add(&source, "let n", 0, "n", TYPE_CAST, Want::Has(needless));
    }

    /// The constant or static `name` of `source`.
    fn item(&mut self, source: &str, name: &str, needless: bool) {
        self.add(source, &format!("{name}:"), 0, name, TYPE_CAST, Want::Has(needless));
    }

    /// `s.a.clone()` in a function of a struct `S` that has `body`.
    fn field(&mut self, body: &str, times: usize) {
        self.field_nth(body, 0, times);
    }

    /// The same for the `nth` `s.a.clone()`.
    fn field_nth(&mut self, body: &str, nth: usize, times: usize) {
        let source = format!("{POINT}pub fn f(s: S, c: bool) -> usize {{ {body} }}");
        self.add(&source, "s.a.clone()", nth, "s.a.clone()", CLONE, Want::Count(times));
    }

    /// `s.a.clone()` of a function that has `body`, among the items `items`.
    fn flow(&mut self, items: &str, body: &str, times: usize) {
        let source = format!("{POINT}{items}\npub fn f(s: S, c: bool) -> usize {{ {body} }}");
        self.add(&source, "s.a.clone()", 0, "s.a.clone()", CLONE, Want::Count(times));
    }
}

impl Batch {
    /// Reads the facts of every case and fails with the cases that differ from what they expect.
    fn run(self) {
        let modules: String = (0..self.cases.len()).map(|index| format!("mod c{index};\n")).collect();
        let mut files: Vec<(String, String)> = vec![("src/lib.rs".to_owned(), modules)];
        files.extend(self.cases.iter().enumerate().map(|(index, case)| (format!("src/c{index}.rs"), case.source.clone())));
        let named: Vec<(&str, &str)> = files.iter().map(|(path, source)| (path.as_str(), source.as_str())).collect();
        let (units, facts) = project(&named);
        let kinds = BTreeSet::from([FactKind::Type]);
        let mut wrong = Vec::new();
        for (case, unit) in self.cases.iter().zip(&units[1..]) {
            let span = Span::from_byte_range(unit.text(), case.start..case.end).expect("span");
            let known = facts.facts_of(unit, &[span], &kinds);
            let found = known.at(&span).annotations.iter().filter(|note| *note == case.note).count();
            let right = match case.want {
                Want::Has(expected) => (found > 0) == expected,
                Want::Count(expected) => found == expected,
            };
            if !right {
                wrong.push(format!("{} at `{}`: {} found, expected {}\n{}", case.note, &case.source[case.start..case.end], found, expectation(&case.want), case.source));
            }
        }
        assert!(wrong.is_empty(), "{} of the cases differ:\n{}", wrong.len(), wrong.join("\n---\n"));
    }
}

fn expectation(want: &Want) -> String {
    match want {
        Want::Has(true) => "the note".to_owned(),
        Want::Has(false) => "no note".to_owned(),
        Want::Count(times) => format!("{times}"),
    }
}

/// A function whose collection `v` of the type `ty` is only written by `statement`.
fn collection(ty: &str, statement: &str) -> String {
    format!("{COLLECTION_USES}pub fn f() {{ let mut v = {ty}::new(); {statement} }}")
}

/// The notes of the first place spelled `snippet` of a one-file project.
fn notes(source: &str, snippet: &str) -> Vec<String> {
    notes_in(&[("src/lib.rs", source)], snippet, 0, snippet)
}

const COLLECTION_USES: &str = "#![allow(unused)]\nuse std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};\n";
const POINT: &str = "pub struct S { pub a: Vec<u8>, pub b: Vec<u8>, pub k: u8 }\n";

mod casts;
mod clones;
mod collections;
mod flow;
mod traits;
