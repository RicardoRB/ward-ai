//! The notes of how a value is used (#1279, #1291): which `.clone()`, collection, cast, lock and
//! imported trait the compiler's facts mark, read back from the facts of snippet projects. The
//! snippets of one test are the files of one project, so the analyzer loads the standard library
//! once for all of them.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::FactKind;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::infrastructure::facts::CompilerFacts;

const MANIFEST: &str = "[package]\nname = \"app\"\nedition = \"2021\"\n";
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
    let units: Vec<SourceUnit> = files.iter().map(|(path, source)| SourceUnit::new(*path, AnalysisLanguage::Rust, *source).expect("unit")).collect();
    let manifests = BTreeMap::from([("Cargo.toml".to_owned(), MANIFEST.to_owned())]);
    let project = ProjectContext::new(units.clone(), manifests, Arc::new(RustFrontend), Arc::new(WorkLimit::serial()));
    let facts = CompilerFacts::new().for_project(&project).expect("facts of the project");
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
        let units: Vec<SourceUnit> = files.iter().map(|(path, source)| SourceUnit::new(path.as_str(), AnalysisLanguage::Rust, source.as_str()).expect("unit")).collect();
        let manifests = BTreeMap::from([("Cargo.toml".to_owned(), MANIFEST.to_owned())]);
        let project = ProjectContext::new(units.clone(), manifests, Arc::new(RustFrontend), Arc::new(WorkLimit::serial()));
        let facts = CompilerFacts::new().for_project(&project).expect("facts of the project");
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

/// The notes of the first place spelled `snippet` of a one-file project.
fn notes(source: &str, snippet: &str) -> Vec<String> {
    notes_in(&[("src/lib.rs", source)], snippet, 0, snippet)
}

#[test]
fn a_clone_of_a_parameter_nothing_reads_again_is_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> Vec<u8> { v.clone() }";
    b.yes(source, "v.clone()", CLONE);
    b.run();
}

#[test]
fn only_the_last_clone_of_a_local_is_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { let a = v.clone(); let b = v.clone(); a.len() + b.len() }";
    b.no_nth(source, "v.clone()", 0, CLONE);
    b.yes_nth(source, "v.clone()", 1, CLONE);
    b.run();
}

#[test]
fn a_clone_of_a_binding_made_by_let_is_noted_after_the_let() {
    let mut b = Batch::new();
    let source = "pub fn f() -> Vec<u8> { let v = vec![1u8]; v.clone() }";
    b.yes(source, "v.clone()", CLONE);
    let touching = "pub fn f() -> Vec<u8> { let v = vec![1u8];v.clone() }";
    b.yes(touching, "v.clone()", CLONE);
    b.run();
}

#[test]
fn a_clone_in_each_branch_of_an_if_is_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(c: bool, v: Vec<u8>) -> Vec<u8> { if c { v.clone() } else { v.clone() } }";
    b.yes_nth(source, "v.clone()", 0, CLONE);
    b.yes_nth(source, "v.clone()", 1, CLONE);
    b.run();
}

#[test]
fn a_clone_in_an_else_if_chain_is_noted_in_every_branch() {
    let source = "pub fn f(c: u8, v: Vec<u8>) -> Vec<u8> { if c == 0 { v.clone() } else if c == 1 { v.clone() } else { v.clone() } }";
    let mut b = Batch::new();
    for nth in 0..BRANCHES {
        b.yes_nth(source, "v.clone()", nth, CLONE);
    }
    b.run();
}

#[test]
fn a_clone_before_an_if_is_not_noted_when_a_branch_clones_again() {
    let mut b = Batch::new();
    let source = "pub fn f(c: bool, v: Vec<u8>) -> usize { let a = v.clone(); let b = if c { v.clone() } else { Vec::new() }; a.len() + b.len() }";
    b.no_nth(source, "v.clone()", 0, CLONE);
    b.run();
}

#[test]
fn a_clone_in_the_then_branch_is_followed_by_a_clone_after_the_if() {
    let mut b = Batch::new();
    let source = "pub fn f(c: bool, v: Vec<u8>) -> usize { let a = if c { v.clone() } else { Vec::new() }; let b = v.clone(); a.len() + b.len() }";
    b.no_nth(source, "v.clone()", 0, CLONE);
    b.yes_nth(source, "v.clone()", 1, CLONE);
    b.run();
}

#[test]
fn a_clone_in_each_arm_of_a_match_is_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(n: u8, v: Vec<u8>) -> Vec<u8> { match n { 0 => v.clone(), _ => v.clone() } }";
    b.yes_nth(source, "v.clone()", 0, CLONE);
    b.yes_nth(source, "v.clone()", 1, CLONE);
    b.run();
}

#[test]
fn a_clone_in_a_match_guard_is_followed_by_the_arms() {
    let mut b = Batch::new();
    let source = "pub fn f(n: u8, v: Vec<u8>) -> Vec<u8> { match n { 0 if v.clone().is_empty() => Vec::new(), _ => v.clone() } }";
    b.no_nth(source, "v.clone()", 0, CLONE);
    b.run();
}

#[test]
fn a_local_that_is_also_read_is_not_cloned_redundantly() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { let a = v.clone(); a.len() + v.len() }";
    b.no(source, "v.clone()", CLONE);
    b.run();
}

#[test]
fn a_local_that_is_moved_after_its_clone_is_not_cloned_redundantly() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { let a = v.clone(); drop(v); a.len() }";
    b.no(source, "v.clone()", CLONE);
    b.run();
}

#[test]
fn a_clone_in_a_loop_is_not_noted_by_the_syntax_walk() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { let mut n = 0; for _ in 0..3 { n += v.clone().len(); } n }";
    b.no(source, "v.clone()", CLONE);
    let looping = "pub fn f(v: Vec<u8>) -> usize { let mut n = 0; while n < 3 { n += v.clone().len(); } n }";
    b.no(looping, "v.clone()", CLONE);
    let endless = "pub fn f(v: Vec<u8>) -> usize { loop { return v.clone().len(); } }";
    b.count(endless, "v.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_in_a_closure_or_an_async_block_is_not_noted() {
    let mut b = Batch::new();
    let closure = "pub fn f(v: Vec<u8>) -> impl Fn() -> Vec<u8> { move || v.clone() }";
    b.no(closure, "v.clone()", CLONE);
    let later = "pub fn f(v: Vec<u8>) -> impl std::future::Future<Output = Vec<u8>> { async move { v.clone() } }";
    b.no(later, "v.clone()", CLONE);
    b.run();
}

#[test]
fn a_binding_made_inside_a_loop_is_cloned_once_for_each_pass() {
    let mut b = Batch::new();
    let source = "pub fn f() -> usize { let mut n = 0; for _ in 0..3 { let v = vec![1u8]; n += v.clone().len(); } n }";
    b.count(source, "v.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_of_a_reference_or_a_copy_value_is_not_noted() {
    let mut b = Batch::new();
    b.no("pub fn f(v: &Vec<u8>) -> Vec<u8> { v.clone() }", "v.clone()", CLONE);
    b.no("pub fn f(v: u8) -> u8 { v.clone() }", "v.clone()", CLONE);
    b.run();
}

#[test]
fn a_clone_whose_result_is_changed_needs_a_mutable_binding_to_be_moved() {
    let mut b = Batch::new();
    let immutable = "pub fn f(v: Vec<u8>) -> usize { let mut w = v.clone(); w.push(1); w.len() }";
    b.yes(immutable, "v.clone()", CLONE);
    let in_place = "pub fn f(v: Vec<u8>) { v.clone().push(1); }";
    b.no(in_place, "v.clone()", CLONE);
    let mutable = "pub fn f(mut v: Vec<u8>) { v.clone().push(1); }";
    b.count(mutable, "v.clone()", CLONE, 1);
    let borrowed = "pub fn f(v: Vec<u8>) { let r = &mut v.clone(); r.push(1); }";
    b.no(borrowed, "v.clone()", CLONE);
    let shared = "pub fn f(v: Vec<u8>) -> usize { let r = &v.clone(); r.len() }";
    b.yes(shared, "v.clone()", CLONE);
    let reading = "pub fn f(v: Vec<u8>) -> usize { v.clone().len() }";
    b.yes(reading, "v.clone()", CLONE);
    let argument = "fn g(v: Vec<u8>) -> usize { v.len() }\npub fn f(v: Vec<u8>) -> usize { g(v.clone()) }";
    b.yes(argument, "v.clone()", CLONE);
    b.run();
}

#[test]
fn a_clone_of_a_binding_that_is_not_plain_or_is_named_in_text_is_left_to_the_flow() {
    let mut b = Batch::new();
    let by_reference = "pub fn f() -> Vec<u8> { let ref v = vec![1u8]; v.clone() }";
    b.no(by_reference, "v.clone()", CLONE);
    let captured = "pub fn f(v: Vec<u8>) -> Vec<u8> { println!(\"{v:?}\"); v.clone() }";
    b.count(captured, "v.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_of_a_name_bound_twice_is_left_to_the_flow() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> Vec<u8> { let v = vec![2u8]; v.clone() }";
    b.count(source, "v.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_of_a_pattern_binding_is_left_to_the_flow() {
    let mut b = Batch::new();
    let source = "pub fn f(p: Option<Vec<u8>>) -> Vec<u8> { match p { Some(v) => v.clone(), None => Vec::new() } }";
    b.count(source, "v.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_before_the_binding_is_made_is_left_to_the_flow() {
    let mut b = Batch::new();
    let source = "static v: [u8; 1] = [1];\npub fn f() -> Vec<u8> { let a = v.clone(); let v = vec![2u8]; v.clone() }";
    b.add(source, "v.clone()", 0, "v.clone()", CLONE, Want::Count(0));
    b.add(source, "v.clone()", 1, "v.clone()", CLONE, Want::Count(1));
    b.run();
}

#[test]
fn a_clone_with_an_argument_or_another_name_is_not_a_clone_of_the_local() {
    let mut b = Batch::new();
    let other = "pub fn f(v: Vec<u8>) -> Vec<u8> { v.to_vec() }";
    b.no(other, "v.to_vec()", CLONE);
    let qualified = "mod m { pub static v: Vec<u8> = Vec::new(); }\npub fn f() -> Vec<u8> { m::v.clone() }";
    b.no(qualified, "m::v.clone()", CLONE);
    b.run();
}

#[test]
fn a_clone_of_a_field_is_noted_when_the_struct_is_not_read_again() {
    let mut b = Batch::new();
    let source = "pub struct S { pub a: Vec<u8>, pub b: Vec<u8> }\npub fn f(s: S) -> Vec<u8> { s.a.clone() }";
    b.count(source, "s.a.clone()", CLONE, 1);
    let again = "pub struct S { pub a: Vec<u8>, pub b: Vec<u8> }\npub fn f(s: S) -> usize { let a = s.a.clone(); a.len() + s.a.len() }";
    b.no(again, "s.a.clone()", CLONE);
    let other = "pub struct S { pub a: Vec<u8>, pub b: Vec<u8> }\npub fn f(s: S) -> usize { let a = s.a.clone(); a.len() + s.b.len() }";
    b.count(other, "s.a.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_cloned_iterator_that_is_only_counted_is_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(v: &[String]) -> usize { v.iter().cloned().count() }";
    b.yes(source, "v.iter().cloned().count()", ITER_CLONED);
    b.run();
}

#[test]
fn a_cloned_iterator_followed_by_a_closure_that_only_borrows_is_noted() {
    let mut b = Batch::new();
    for method in ["map", "for_each", "all", "any"] {
        let source = format!("pub fn f(v: &[String]) {{ let _ = v.iter().cloned().{method}(|s| s.is_empty()); }}");
        let call = format!("v.iter().cloned().{method}(|s| s.is_empty())");
        b.yes(&source, &call, ITER_CLONED);
    }
    b.run();
}

#[test]
fn a_cloned_iterator_with_a_closure_that_ignores_or_borrows_its_item_is_noted() {
    let mut b = Batch::new();
    let ignored = "pub fn f(v: &[String]) -> usize { v.iter().cloned().map(|_| 1).count() }";
    b.yes(ignored, "v.iter().cloned().map(|_| 1)", ITER_CLONED);
    let twice = "pub fn f(v: &[String]) -> Vec<usize> { v.iter().cloned().map(|s| s.len() + s.len()).collect() }";
    b.yes(twice, "v.iter().cloned().map(|s| s.len() + s.len())", ITER_CLONED);
    b.run();
}

#[test]
fn a_cloned_iterator_whose_closure_needs_the_owned_item_is_not_noted() {
    let mut b = Batch::new();
    let owned = "pub fn f(v: &[String]) -> Vec<Vec<u8>> { v.iter().cloned().map(|s| s.into_bytes()).collect() }";
    b.no(owned, "v.iter().cloned().map(|s| s.into_bytes())", ITER_CLONED);
    let returned = "pub fn f(v: &[String]) -> Vec<String> { v.iter().cloned().map(|s| s).collect() }";
    b.no(returned, "v.iter().cloned().map(|s| s)", ITER_CLONED);
    let mutable = "pub fn f(v: &[String]) -> usize { v.iter().cloned().map(|mut s| { s.push('a'); s.len() }).count() }";
    b.no(mutable, "v.iter().cloned().map(|mut s| { s.push('a'); s.len() })", ITER_CLONED);
    let typed = "pub fn f(v: &[String]) -> usize { v.iter().cloned().map(|s: String| s.len()).count() }";
    b.no(typed, "v.iter().cloned().map(|s: String| s.len())", ITER_CLONED);
    let shadowed = "pub fn f(v: &[String]) -> usize { v.iter().cloned().map(|s| { let s = 1usize; s }).count() }";
    b.no(shadowed, "v.iter().cloned().map(|s| { let s = 1usize; s })", ITER_CLONED);
    let formatted = "pub fn f(v: &[String]) -> Vec<String> { v.iter().cloned().map(|s| format!(\"{s}\")).collect() }";
    b.no(formatted, "v.iter().cloned().map(|s| format!(\"{s}\"))", ITER_CLONED);
    let in_a_macro = "pub fn f(v: &[String]) -> Vec<String> { v.iter().cloned().map(|s| format!(\"{}\", s)).collect() }";
    b.no(in_a_macro, "v.iter().cloned().map(|s| format!(\"{}\", s))", ITER_CLONED);
    let pattern = "pub fn f(v: &[(String, u8)]) -> usize { v.iter().cloned().map(|(s, _)| s.len()).count() }";
    b.no(pattern, "v.iter().cloned().map(|(s, _)| s.len())", ITER_CLONED);
    b.run();
}

#[test]
fn a_cloned_iterator_that_is_collected_or_of_copy_items_is_not_noted() {
    let mut b = Batch::new();
    let collected = "pub fn f(v: &[String]) -> Vec<String> { v.iter().cloned().collect() }";
    b.no(collected, "v.iter().cloned().collect()", ITER_CLONED);
    let last = "pub fn f(v: &[String]) -> Option<String> { v.iter().cloned().last() }";
    b.no(last, "v.iter().cloned().last()", ITER_CLONED);
    let copy = "pub fn f(v: &[u8]) -> usize { v.iter().cloned().count() }";
    b.no(copy, "v.iter().cloned().count()", ITER_CLONED);
    let two = "pub fn f(v: &[String]) -> bool { v.iter().cloned().all(|a| a.is_empty()) && v.iter().cloned().any(|a| a.is_empty()) }";
    b.yes(two, "v.iter().cloned().all(|a| a.is_empty())", ITER_CLONED);
    b.run();
}

#[test]
fn the_cloned_of_an_option_is_not_an_iterator_clone() {
    let mut b = Batch::new();
    let source = "pub fn f(o: Option<&String>) -> usize { o.cloned().map(|s| s.len()).unwrap_or(0) }";
    b.no(source, "o.cloned().map(|s| s.len())", ITER_CLONED);
    b.run();
}

#[test]
fn a_cloned_iterator_of_an_unknown_type_is_not_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(v: &[Missing]) -> usize { v.iter().cloned().count() }";
    b.no(source, "v.iter().cloned().count()", ITER_CLONED);
    b.run();
}

#[test]
fn a_cloned_method_that_is_not_the_iterators_is_not_noted() {
    let mut b = Batch::new();
    let source = "pub struct W(Vec<String>);\nimpl W { pub fn cloned(&self) -> std::vec::IntoIter<String> { self.0.clone().into_iter() } }\npub fn f(w: &W) -> usize { w.cloned().count() }";
    b.no(source, "w.cloned().count()", ITER_CLONED);
    b.run();
}

#[test]
fn a_cloned_with_an_argument_is_not_the_iterator_method() {
    let mut b = Batch::new();
    let source = "pub struct W;\nimpl W { pub fn cloned(&self, _n: u8) -> std::vec::IntoIter<String> { Vec::new().into_iter() } }\npub fn f(w: &W) -> usize { w.cloned(1).count() }";
    b.no(source, "w.cloned(1).count()", ITER_CLONED);
    b.run();
}

const WRITES: [&str; 17] = [
    "push", "push_back", "push_front", "insert", "extend", "clear", "sort", "sort_by", "sort_by_key", "sort_unstable", "sort_unstable_by",
    "sort_unstable_by_key", "reverse", "dedup", "truncate", "reserve", "shrink_to_fit",
];
const COLLECTIONS: [&str; 7] = ["Vec", "VecDeque", "HashMap", "HashSet", "BTreeMap", "BTreeSet", "BinaryHeap"];
const COLLECTION_USES: &str = "#![allow(unused)]\nuse std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};\n";

/// A function whose collection `v` of the type `ty` is only written by `statement`.
fn collection(ty: &str, statement: &str) -> String {
    format!("{COLLECTION_USES}pub fn f() {{ let mut v = {ty}::new(); {statement} }}")
}

#[test]
fn a_collection_that_is_only_pushed_to_is_noted() {
    let mut b = Batch::new();
    b.collection(&collection("Vec::<u8>", "v.push(1);"), true);
    b.run();
}

#[test]
fn every_writing_method_leaves_a_collection_unread() {
    let mut b = Batch::new();
    for method in WRITES {
        let source = collection("Vec::<u8>", &format!("v.{method}(1);"));
        b.collection(&source, true);
    }
    b.run();
}

#[test]
fn every_standard_collection_is_a_collection() {
    let mut b = Batch::new();
    for name in COLLECTIONS {
        let source = collection(name, "v.clear();");
        b.collection(&source, true);
    }
    b.run();
}

#[test]
fn other_types_are_not_collections() {
    let mut b = Batch::new();
    b.collection(&collection("String", "v.clear();"), false);
    let own = "struct Vec;\nimpl Vec { fn new() -> Vec { Vec } fn clear(&mut self) {} }\npub fn f() { let mut v = Vec::new(); v.clear(); }";
    b.collection(own, false);
    let unknown = "pub fn f() { let mut v = Missing::new(); v.clear(); }";
    b.collection(unknown, false);
    b.run();
}

#[test]
fn a_collection_that_is_read_is_not_noted() {
    let mut b = Batch::new();
    b.collection(&collection("Vec::<u8>", "v.push(1); let n = v.len();"), false);
    b.collection(&collection("Vec::<u8>", "v.push(1); v.pop();"), false);
    b.collection(&collection("Vec::<u8>", "v.push(1); drop(v);"), false);
    b.collection(&collection("Vec::<u8>", "let n = v.push(1);"), false);
    b.collection(&collection("Vec::<u8>", "let w = &v;"), false);
    b.run();
}

#[test]
fn a_collection_that_is_never_used_or_not_mutable_is_not_noted() {
    let mut b = Batch::new();
    b.collection(&collection("Vec::<u8>", ""), false);
    let immutable = format!("{COLLECTION_USES}pub fn f() {{ let v = Vec::<u8>::new(); v.clear(); }}");
    b.no_in(&immutable, "let v", "v", NEVER_READ);
    b.run();
}

#[test]
fn a_collection_named_in_a_format_string_is_not_noted() {
    let mut b = Batch::new();
    b.collection(&collection("Vec::<u8>", "v.push(1); println!(\"{v:?}\");"), false);
    b.collection(&collection("Vec::<u8>", "v.push(1); println!(\"{}\", v.len());"), false);
    b.run();
}

#[test]
fn a_collection_whose_name_is_bound_twice_is_not_noted() {
    let mut b = Batch::new();
    b.collection(&collection("Vec::<u8>", "v.push(1); { let mut v = Vec::<u8>::new(); v.push(2); }"), false);
    b.run();
}

#[test]
fn a_collection_whose_slot_is_only_written_through_entry_is_noted() {
    let mut b = Batch::new();
    b.entry_slot("v.entry(1).or_default();", true);
    b.entry_slot("v.entry(1).or_insert(Vec::new());", true);
    b.entry_slot("v.entry(1).or_insert_with(Vec::new);", true);
    b.entry_slot("v.entry(1).or_insert_with_key(|_| Vec::new());", true);
    b.entry_slot("v.entry(1).or_default().push(2);", true);
    b.entry_slot("v.entry(1).or_default().extend([2]);", true);
    b.entry_slot("*v.entry(1).or_default() = Vec::new();", true);
    b.entry_slot("*v.entry(1).or_default() += 1;", true);
    b.run();
}

#[test]
fn a_collection_whose_entry_slot_is_read_is_not_noted() {
    let mut b = Batch::new();
    b.entry_slot("let slot = v.entry(1).or_default();", false);
    b.entry_slot("let n = v.entry(1).or_default().len();", false);
    b.entry_slot("v.entry(1).or_default().len();", false);
    b.entry_slot("let n = *v.entry(1).or_default();", false);
    b.entry_slot("let e = v.entry(1);", false);
    b.entry_slot("v.entry(1).and_modify(|slot| slot.clear());", false);
    b.entry_slot("v.other(1).or_default();", false);
    b.entry_slot("-v.entry(1).or_default();", false);
    b.entry_slot("-v.entry(1).or_default() = 5;", false);
    b.entry_slot("let mut x = Vec::new(); x = *v.entry(1).or_default();", false);
    b.entry_slot("*v.entry(1).or_default() + 1;", false);
    b.entry_slot("v.entry(1).or_default().pop();", false);
    b.entry_slot("let n = v.entry(1).or_default().push(1);", false);
    b.run();
}

#[test]
fn a_write_that_ends_the_function_is_not_a_statement() {
    let mut b = Batch::new();
    let tail = format!("{COLLECTION_USES}pub fn f() {{ let mut v = HashMap::<u8, u8>::new(); *v.entry(1).or_default() = 5 }}");
    b.collection(&tail, false);
    let write = format!("{COLLECTION_USES}pub fn f() {{ let mut v = HashMap::<u8, Vec<u8>>::new(); v.entry(1).or_default().push(2) }}");
    b.collection(&write, false);
    b.run();
}


#[test]
fn a_write_lock_whose_guard_only_reads_is_noted() {
    let mut b = Batch::new();
    b.lock("let g = l.write().unwrap(); g.len()", true);
    b.lock("let g = l.write().expect(\"poisoned\"); g.len() + g.capacity()", true);
    b.run();
}

#[test]
fn a_write_lock_whose_guard_changes_the_value_is_not_noted() {
    let mut b = Batch::new();
    b.lock("let mut g = l.write().unwrap(); g.push(1); g.len()", false);
    b.lock("let g = l.write().unwrap(); g.len() + g.iter().count() + { let mut h = g; h.pop(); 0 }", false);
    b.run();
}

#[test]
fn a_write_lock_guard_that_is_never_used_or_not_called_is_not_noted() {
    let mut b = Batch::new();
    b.lock("let _g = l.write().unwrap(); 0", false);
    b.lock("let g = l.write().unwrap(); let n = (*g).len(); n", false);
    b.lock("let g = l.write().unwrap(); drop(g); 0", false);
    b.run();
}

#[test]
fn a_guard_named_in_a_format_string_or_bound_twice_is_not_noted() {
    let mut b = Batch::new();
    b.lock("let g = l.write().unwrap(); println!(\"{g:?}\"); g.len()", false);
    b.lock("let g = l.write().unwrap(); let g = 1usize; g", false);
    b.run();
}

#[test]
fn a_read_lock_or_another_unwrap_is_not_a_write_lock_for_reading() {
    let mut b = Batch::new();
    b.lock("let g = l.read().unwrap(); g.len()", false);
    b.lock("let g = l.write().unwrap_or_else(|e| e.into_inner()); g.len()", false);
    b.lock("let g = l.write().unwrap_or_default(); g.len()", false);
    b.lock("let g = l.write().ok().unwrap(); g.len()", false);
    b.run();
}

#[test]
fn a_write_method_of_another_type_is_not_a_write_lock() {
    let mut b = Batch::new();
    let source = "pub struct L;\nimpl L { pub fn write(&self) -> Result<String, ()> { Ok(String::new()) } }\npub fn f(l: &L) -> usize { let g = l.write().unwrap(); g.len() }";
    b.no(source, "l.write()", WRITE_LOCK);
    b.run();
}


#[test]
fn a_number_that_is_only_cast_to_a_type_that_holds_it_is_noted() {
    let mut b = Batch::new();
    b.cast("let n = 3u8; n as u64", true);
    b.cast("let n: u8 = 3; n as u64", true);
    b.cast("let n: u8 = 3; (n as u64) + (n as u64)", true);
    b.run();
}

#[test]
fn a_number_cast_to_two_types_or_used_otherwise_is_not_noted() {
    let mut b = Batch::new();
    b.cast("let n = 3u8; (n as u64) + (n as u32) as u64", false);
    b.cast("let n = 3u8; n as u64 + u64::from(n)", false);
    b.cast("let n = 3u8; let m = n; m as u64", false);
    b.cast("let n = 3u8; n as u64; println!(\"{n}\"); 0", false);
    b.run();
}

#[test]
fn a_number_that_is_not_cast_at_all_is_not_noted() {
    let mut b = Batch::new();
    b.cast("let n = 3u8; 0", false);
    b.run();
}

#[test]
fn a_number_cast_to_its_own_type_or_a_non_number_is_not_noted() {
    let mut b = Batch::new();
    b.cast("let n = 3u8; n as u8 as u128", false);
    b.cast("let n = 3u8; n as char as u128", false);
    b.run();
}

#[test]
fn a_number_with_no_written_type_is_not_noted() {
    let mut b = Batch::new();
    b.cast("let n = 3; n as u64", false);
    b.cast("let n: Wide = 3; n as u64", false);
    b.cast("let n = 3foo; n as u64", false);
    b.run();
}

/// `(declared type, value, cast target, whether the cast is needless)`.
type CastRow = (&'static str, &'static str, &'static str, bool);

fn cast_rows(b: &mut Batch, rows: &[CastRow]) {
    for (declared, value, target, expected) in rows {
        let statement = format!("let n: {declared} = {value}; n as {target} as u128");
        b.cast(&statement, *expected);
    }
}

#[test]
fn an_unsigned_number_is_cast_without_loss_to_a_wider_or_signed_type_that_holds_it() {
    let mut b = Batch::new();
    cast_rows(&mut b, &[
        ("u8", "255", "u16", true),
        ("u8", "255", "i16", true),
        ("u8", "255", "i8", false),
        ("u8", "127", "i8", true),
        ("u8", "128", "i8", false),
        ("u8", "0", "i8", true),
        ("u64", "255", "u8", true),
        ("u64", "256", "u8", false),
        ("u64", "65535", "u16", true),
        ("u64", "65536", "u16", false),
        ("u64", "4294967295", "u32", true),
        ("u64", "4294967296", "u32", false),
        ("u64", "9223372036854775807", "i64", true),
        ("u64", "9223372036854775808", "i64", false),
        ("u64", "5", "i128", true),
        ("u64", "5", "u128", true),
        ("u32", "5", "usize", true),
        ("u32", "65535", "usize", true),
        ("u32", "65536", "usize", false),
        ("u32", "32767", "isize", true),
        ("u32", "32768", "isize", false),
        ("u8", "7", "isize", true),
        ("u128", "5", "u64", true),
    ]);
    b.run();
}

#[test]
fn a_signed_number_is_cast_without_loss_only_when_it_is_in_the_range_of_the_target() {
    let mut b = Batch::new();
    cast_rows(&mut b, &[
        ("i32", "-1", "u32", false),
        ("i32", "-1", "i64", true),
        ("i64", "-128", "i8", true),
        ("i64", "-129", "i8", false),
        ("i64", "127", "i8", true),
        ("i64", "128", "i8", false),
        ("i64", "-32768", "i16", true),
        ("i64", "-32769", "i16", false),
        ("i64", "32767", "i16", true),
        ("i64", "32768", "i16", false),
        ("i64", "-2147483648", "i32", true),
        ("i64", "-2147483649", "i32", false),
        ("i64", "2147483647", "i32", true),
        ("i64", "2147483648", "i32", false),
        ("i128", "-9223372036854775808", "i64", true),
        ("i128", "-9223372036854775809", "i64", false),
        ("i128", "9223372036854775807", "i64", true),
        ("i128", "9223372036854775808", "i64", false),
        ("i8", "-5", "i128", true),
        ("i8", "5", "u128", true),
        ("i8", "-5", "u128", false),
        ("i8", "5", "u8", true),
        ("i64", "-32768", "isize", true),
        ("i64", "-32769", "isize", false),
        ("i64", "32767", "isize", true),
        ("i64", "32768", "isize", false),
    ]);
    b.run();
}

#[test]
fn a_number_is_cast_to_a_float_only_when_its_significand_holds_it() {
    let mut b = Batch::new();
    cast_rows(&mut b, &[
        ("u32", "16777216", "f32", true),
        ("u32", "16777217", "f32", false),
        ("i32", "-16777216", "f32", true),
        ("i32", "-16777217", "f32", false),
        ("u64", "9007199254740992", "f64", true),
        ("u64", "9007199254740993", "f64", false),
        ("i64", "-9007199254740992", "f64", true),
        ("i64", "-9007199254740993", "f64", false),
        ("u32", "16777217", "f64", true),
        ("u64", "16777216", "f64", true),
    ]);
    b.run();
}

#[test]
fn a_float_is_cast_between_float_types_only_when_both_read_the_literal_alike() {
    let mut b = Batch::new();
    cast_rows(&mut b, &[
        ("f32", "1.5", "f64", true),
        ("f64", "1.5", "f32", true),
        ("f32", "0.1", "f64", false),
        ("f64", "0.1", "f32", false),
        ("f32", "2.0", "f64", true),
        ("f32", "1_0.2_5", "f64", true),
        ("f32", "1e40", "f64", false),
        ("f64", "1e300", "f32", false),
        ("f32", "1.5", "u8", false),
        ("f32", "1.5", "i32", false),
        ("u8", "3", "f32", true),
    ]);
    b.run();
}

#[test]
fn a_float_with_a_suffix_is_cast_when_its_text_is_exact() {
    let mut b = Batch::new();
    b.cast("let n = 1.5f32; n as f64", true);
    b.cast("let n = 1.5_f32; n as f64", true);
    b.cast("let n = 1.5f64; n as f32", true);
    b.cast("let n = 0.1f32; n as f64", false);
    b.cast("let n = 1.5f16; n as f64", false);
    b.run();
}

#[test]
fn a_negated_constant_is_cast_by_its_negative_value() {
    let mut b = Batch::new();
    b.cast("let n = -5i8; n as i64", true);
    b.cast("let n = -5i8; n as u64", false);
    b.cast("let n = -128i16; n as i8", true);
    b.cast("let n = -129i16; n as i8", false);
    b.cast("let n = -1.5f32; n as f64", true);
    b.cast("let n = -0.1f32; n as f64", false);
    b.cast("let n = - -5i8; n as i64", true);
    b.cast("let n = !5u8; n as u64", false);
    b.cast("let n = (5u8); n as u64", true);
    b.cast("let n = ((5u8)); n as u64", true);
    b.cast("let n = -(5i8); n as i64", true);
    b.run();
}

#[test]
fn an_arithmetic_constant_is_cast_by_its_value() {
    let mut b = Batch::new();
    b.cast("let n = 100u32 + 100; n as u8", true);
    b.cast("let n = 200u32 + 100; n as u8", false);
    b.cast("let n = 300u32 - 100; n as u8", true);
    b.cast("let n = 20u32 * 20; n as u8", false);
    b.cast("let n = 10u32 * 10; n as u8", true);
    b.cast("let n = 1000u32 / 5; n as u8", true);
    b.cast("let n = 1000u32 / 2; n as u8", false);
    b.cast("let n = 1000u32 % 300; n as u8", true);
    b.cast("let n = 1000u32 % 700; n as u8", false);
    b.cast("let n = 2u8 + 3 * 4 - 1; n as u64", true);
    b.run();
}

#[test]
fn a_constant_that_cannot_be_worked_out_is_not_cast_needlessly() {
    let mut b = Batch::new();
    b.cast("let n = 1u32 << 2; n as u64", false);
    b.cast("let n = 6u32 | 1; n as u64", false);
    b.cast("let n = 6u32 & 3; n as u64", false);
    b.cast("let n = 6u32 ^ 3; n as u64", false);
    b.cast("let n = 1u32 / 0; n as u64", false);
    b.cast("let n = 1u32 % 0; n as u64", false);
    b.cast("let n = 2u8 + 3u16; n as u64", false);
    b.cast("let n = 2u8 + 3u8; n as u64", true);
    b.cast("let n = 2u8 + 3.5; n as u64", false);
    b.cast("let n = 1.5f32 + 2.5; n as f64", false);
    b.cast("let n = compute(); n as u64", false);
    b.cast("let n = 1u32 == 1; n as u64", false);
    b.cast("let n = 2u32 < 3; n as u64", false);
    b.cast("let n = true; n as u64", false);
    b.cast("let n = 'a'; n as u64", false);
    b.cast("let n = 340282366920938463463374607431768211455u128; n as u64", false);
    b.run();
}

#[test]
fn a_binding_shadowed_in_the_function_is_not_cast_needlessly() {
    let mut b = Batch::new();
    b.cast("let n = 3u8; let n = 4u8; n as u64", false);
    b.run();
}


#[test]
fn a_private_constant_that_is_only_cast_is_noted() {
    let mut b = Batch::new();
    b.item("const N: u8 = 3;\npub fn f() -> u64 { N as u64 }", "N", true);
    b.item("static N: u8 = 3;\npub fn f() -> u64 { N as u64 }", "N", true);
    b.run();
}

#[test]
fn a_constant_that_something_outside_the_function_can_read_is_not_noted() {
    let mut b = Batch::new();
    b.item("pub const N: u8 = 3;\npub fn f() -> u64 { N as u64 }", "N", false);
    b.item("pub static N: u8 = 3;\npub fn f() -> u64 { N as u64 }", "N", false);
    b.item("static mut N: u8 = 3;\npub fn f() -> u64 { unsafe { N as u64 } }", "N", false);
    b.run();
}

#[test]
fn a_constant_of_a_file_with_child_modules_is_not_noted() {
    let mut b = Batch::new();
    b.item("mod other;\nconst N: u8 = 3;\npub fn f() -> u64 { N as u64 }", "N", false);
    b.item("mod other { pub fn g() {} }\nconst N: u8 = 3;\npub fn f() -> u64 { N as u64 }", "N", true);
    b.run();
}

#[test]
fn a_constant_of_a_function_is_read_through_that_function() {
    let mut b = Batch::new();
    b.item("pub fn f() -> u64 { const N: u8 = 3; N as u64 }", "N", true);
    b.item("mod other;\npub fn f() -> u64 { const N: u8 = 3; N as u64 }", "N", true);
    b.item("pub fn f() -> u64 { const N: u8 = 3; N as u64 + u64::from(N) }", "N", false);
    b.run();
}

#[test]
fn a_constant_used_without_a_cast_is_not_noted() {
    let mut b = Batch::new();
    b.item("const N: u8 = 3;\npub fn f() -> u64 { N as u64 }\npub fn g() -> u8 { N }", "N", false);
    b.item("const N: u8 = 3;\npub fn f() -> u64 { N as u64 }\npub fn g() -> u32 { N as u32 }", "N", false);
    b.run();
}

#[test]
fn a_constant_cast_to_a_type_that_loses_it_is_not_noted() {
    let mut b = Batch::new();
    b.item("const N: u64 = 300;\npub fn f() -> u8 { N as u8 }", "N", false);
    b.item("const N: u64 = 200;\npub fn f() -> u8 { N as u8 }", "N", true);
    b.run();
}

#[test]
fn a_constant_of_a_float_is_cast_when_exact() {
    let mut b = Batch::new();
    b.item("const N: f32 = 1.5;\npub fn f() -> f64 { N as f64 }", "N", true);
    b.item("const N: f32 = 0.1;\npub fn f() -> f64 { N as f64 }", "N", false);
    b.run();
}

const LAYER: &str = "#![allow(unused)]\n";

#[test]
fn a_trait_imported_by_name_that_only_its_methods_use_is_noted() {
    let mut b = Batch::new();
    let source = format!("{LAYER}use std::io::Write;\npub fn f(out: &mut Vec<u8>) {{ out.write_all(b\"x\").unwrap(); }}");
    b.yes_in(&source, "use std::io::Write;", "std::io::Write", TRAIT_NAME);
    b.run();
}

#[test]
fn a_trait_whose_macro_calls_its_method_is_noted() {
    let mut b = Batch::new();
    let source = format!("{LAYER}use std::fmt::Write;\npub fn f(out: &mut String) {{ write!(out, \"x\").unwrap(); }}");
    b.yes_in(&source, "use std::fmt::Write;", "std::fmt::Write", TRAIT_NAME);
    b.run();
}

fn nested_macros(depth: usize) -> String {
    let mut source = format!("{LAYER}use std::fmt::Write;\nmacro_rules! m0 {{ ($s:expr) => {{ write!($s, \"x\").unwrap() }}; }}\n");
    for level in 1..=depth {
        source.push_str(&format!("macro_rules! m{level} {{ ($s:expr) => {{ m{previous}!($s) }}; }}\n", previous = level - 1));
    }
    source.push_str(&format!("pub fn f(out: &mut String) {{ m{depth}!(out); }}"));
    source
}

#[test]
fn the_macros_a_call_expands_to_are_followed_to_a_fixed_depth() {
    let mut b = Batch::new();
    let reached = nested_macros(REACHED_DEPTH);
    b.yes_in(&reached, "use std::fmt::Write;", "std::fmt::Write", TRAIT_NAME);
    let beyond = nested_macros(TOO_DEEP);
    b.no_in(&beyond, "use std::fmt::Write;", "std::fmt::Write", TRAIT_NAME);
    b.run();
}

#[test]
fn a_trait_whose_name_is_spelled_elsewhere_is_not_noted() {
    let mut b = Batch::new();
    let typed = format!("{LAYER}use std::io::Write;\npub fn f(out: &mut Vec<u8>, w: &mut dyn Write) {{ out.write_all(b\"x\").unwrap(); }}");
    b.no_in(&typed, "use std::io::Write;", "std::io::Write", TRAIT_NAME);
    let comment = format!("{LAYER}use std::io::Write;\n// Write\npub fn f(out: &mut Vec<u8>) {{ out.write_all(b\"x\").unwrap(); }}");
    b.no_in(&comment, "use std::io::Write;", "std::io::Write", TRAIT_NAME);
    b.run();
}

#[test]
fn a_trait_none_of_the_calls_reaches_is_not_noted() {
    let mut b = Batch::new();
    let source = format!("{LAYER}use std::io::Write;\npub fn f(out: &mut Vec<u8>) {{ out.push(1); }}");
    b.no_in(&source, "use std::io::Write;", "std::io::Write", TRAIT_NAME);
    b.run();
}

#[test]
fn a_public_attributed_or_renamed_trait_import_is_not_noted() {
    let mut b = Batch::new();
    let body = "pub fn f(out: &mut Vec<u8>) { out.write_all(b\"x\").unwrap(); }";
    for import in ["pub use std::io::Write;", "#[cfg(test)] use std::io::Write;", "use std::io::Write as W;"] {
        let source = format!("{LAYER}{import}\n{body}");
        b.no_in(&source, import, "std::io::Write", TRAIT_NAME);
    }
    b.run();
}

#[test]
fn only_the_traits_of_a_group_that_calls_reach_are_noted() {
    let mut b = Batch::new();
    let source = format!("{LAYER}use std::io::{{Read, Write}};\npub fn f(out: &mut Vec<u8>) {{ out.write_all(b\"x\").unwrap(); }}");
    b.yes_in(&source, "{Read, Write}", "Write", TRAIT_NAME);
    b.no_in(&source, "{Read, Write}", "Read", TRAIT_NAME);
    b.run();
}

#[test]
fn a_glob_import_is_not_noted() {
    let mut b = Batch::new();
    let source = format!("{LAYER}use std::io::*;\npub fn f(out: &mut Vec<u8>) {{ out.write_all(b\"x\").unwrap(); }}");
    b.no_in(&source, "use std::io::*;", "std::io::*", TRAIT_NAME);
    b.run();
}

#[test]
fn a_name_that_is_also_a_macro_is_not_an_imported_trait() {
    let mut b = Batch::new();
    let source = format!("{LAYER}use std::hash::Hash;\npub fn f(x: u8, h: &mut std::collections::hash_map::DefaultHasher) {{ x.hash(h); }}");
    b.no_in(&source, "use std::hash::Hash;", "std::hash::Hash", TRAIT_NAME);
    b.run();
}

#[test]
fn an_import_that_is_not_a_trait_is_not_noted() {
    let mut b = Batch::new();
    let source = format!("{LAYER}use std::collections::HashMap;\npub fn f() -> usize {{ let m: HashMap<u8, u8> = HashMap::new(); m.len() }}");
    b.no_in(&source, "use std::collections::HashMap;", "std::collections::HashMap", TRAIT_NAME);
    b.run();
}

#[test]
fn a_trait_of_a_file_with_child_files_is_noted_only_when_no_file_spells_it() {
    let lib = format!("{LAYER}mod other;\nuse std::io::Write;\npub fn f(out: &mut Vec<u8>) {{ out.write_all(b\"x\").unwrap(); }}");
    let quiet = "pub fn g() {}\n";
    let spelling = "use std::io::Write;\npub fn g(w: &mut dyn Write) {}\n";
    let noted_with = |other: &str| notes_in(&[("src/lib.rs", lib.as_str()), ("src/other.rs", other)], "use std::io::Write;", 0, "std::io::Write").iter().any(|note| note == TRAIT_NAME);
    assert!(noted_with(quiet));
    assert!(!noted_with(spelling));
}

#[test]
fn a_trait_of_a_file_whose_modules_are_inline_ignores_other_files() {
    let lib = format!("{LAYER}mod other {{ pub fn h() {{}} }}\nuse std::io::Write;\npub fn f(out: &mut Vec<u8>) {{ out.write_all(b\"x\").unwrap(); }}");
    let spelling = "use std::io::Write;\npub fn g(w: &mut dyn Write) {}\n";
    let found = notes_in(&[("src/lib.rs", lib.as_str()), ("src/unrelated.rs", spelling)], "use std::io::Write;", 0, "std::io::Write");
    assert!(found.iter().any(|note| note == TRAIT_NAME));
}

#[test]
fn a_borrow_of_a_reference_that_the_compiler_dereferences_again_is_needless() {
    let mut b = Batch::new();
    let source = "fn g(s: &String) -> usize { s.len() }\npub fn f(x: &String) -> usize { g(&x) }";
    b.yes(source, "&x", NEEDLESS_BORROW);
    let string = "fn g(s: &str) -> usize { s.len() }\npub fn f(x: &String) -> usize { g(&x) }";
    b.yes(string, "&x", NEEDLESS_BORROW);
    b.run();
}

#[test]
fn the_borrow_in_parentheses_is_reported_at_the_parentheses() {
    let mut b = Batch::new();
    let source = "fn g(s: &String) -> usize { s.len() }\npub fn f(x: &String) -> usize { g((&x)) }";
    b.yes(source, "(&x)", NEEDLESS_BORROW);
    b.no(source, "&x", NEEDLESS_BORROW);
    b.run();
}

#[test]
fn a_borrow_that_the_place_needs_is_not_needless() {
    let mut b = Batch::new();
    let generic = "fn g<T>(_t: T) {}\npub fn f(x: &String) { g(&x) }";
    b.no(generic, "&x", NEEDLESS_BORROW);
    let wanted = "fn g(_s: &&String) {}\npub fn f(x: &String) { g(&x) }";
    b.no(wanted, "&x", NEEDLESS_BORROW);
    let owned = "fn g(_s: &String) {}\npub fn f(x: String) { g(&x) }";
    b.no(owned, "&x", NEEDLESS_BORROW);
    let mutable = "fn g(_s: &String) {}\npub fn f(x: &mut String) { g(&x) }";
    b.no(mutable, "&x", NEEDLESS_BORROW);
    let unsized_array = "fn g(_s: &[u8]) {}\npub fn f(x: &[u8; 3]) { g(&x) }";
    b.no(unsized_array, "&x", NEEDLESS_BORROW);
    let unknown = "fn g(_s: &String) {}\npub fn f(x: &Missing) { g(&x) }";
    b.no(unknown, "&x", NEEDLESS_BORROW);
    b.run();
}

#[test]
fn a_mutable_or_raw_borrow_is_not_a_needless_borrow() {
    let mut b = Batch::new();
    let mutable = "fn g(_s: &String) {}\npub fn f(mut x: &String) { g(&mut x) }";
    b.no(mutable, "&mut x", NEEDLESS_BORROW);
    let raw = "pub fn f(x: &String) -> *const &String { &raw const x }";
    b.no(raw, "&raw const x", NEEDLESS_BORROW);
    b.run();
}

#[test]
fn a_method_that_takes_its_receiver_by_shared_reference_is_noted() {
    let mut b = Batch::new();
    b.yes("pub fn f(s: String) -> usize { s.len() }", "s.len()", SHARED_RECEIVER);
    b.yes("pub fn f(s: &String) -> usize { s.len() }", "s.len()", SHARED_RECEIVER);
    b.yes("pub fn f(s: &mut String) -> usize { s.len() }", "s.len()", SHARED_RECEIVER);
    b.run();
}

#[test]
fn a_method_that_changes_or_consumes_its_receiver_is_not_noted() {
    let mut b = Batch::new();
    b.no("pub fn f(mut s: String) { s.push('a') }", "s.push('a')", SHARED_RECEIVER);
    b.no("pub fn f(s: String) -> Vec<u8> { s.into_bytes() }", "s.into_bytes()", SHARED_RECEIVER);
    b.no("pub fn f(x: u8) -> u32 { x.count_ones() }", "x.count_ones()", SHARED_RECEIVER);
    b.run();
}

#[test]
fn the_notes_of_an_expression_are_exactly_the_ones_it_has() {
    let source = "pub fn f(s: String) -> usize { s.len() }";
    assert_eq!(notes(source, "s.len()"), [SHARED_RECEIVER]);
    assert!(notes(source, "s").is_empty());
    assert!(notes("pub fn f(mut s: String) { s.push('a') }", "s.push('a')").is_empty());
}

const POINT: &str = "pub struct S { pub a: Vec<u8>, pub b: Vec<u8>, pub k: u8 }\n";

#[test]
fn the_last_clone_of_a_field_is_noted_by_the_flow_of_the_function() {
    let mut b = Batch::new();
    b.field("let a = s.a.clone(); a.len()", 1);
    b.field("let a = s.a.clone(); a.len() + s.b.len()", 1);
    b.field("let a = s.a.clone(); a.len() + usize::from(s.k)", 1);
    b.run();
}

#[test]
fn a_clone_of_a_local_is_noted_by_the_syntax_walk_and_the_flow() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { let a = v.clone(); a.len() }";
    b.count(source, "v.clone()", CLONE, 2);
    b.run();
}

#[test]
fn a_clone_of_a_field_that_the_function_reads_again_is_not_noted() {
    let mut b = Batch::new();
    b.field("let a = s.a.clone(); a.len() + s.a.len()", 0);
    b.field("let a = s.a.clone(); a.len() + s.a.iter().count()", 0);
    b.field("let a = s.a.clone(); let t = s; a.len() + t.b.len()", 0);
    b.field("let a = s.a.clone(); drop(s.a); a.len()", 0);
    b.field_nth("let a = s.a.clone(); let b = s.a.clone(); a.len() + b.len()", 0, 0);
    b.field_nth("let a = s.a.clone(); let b = s.a.clone(); a.len() + b.len()", 1, 1);
    b.run();
}

#[test]
fn a_clone_of_a_field_read_on_one_path_only_is_not_noted() {
    let mut b = Batch::new();
    b.field("let a = s.a.clone(); if c { return a.len() + s.a.len(); } a.len()", 0);
    b.field("let a = s.a.clone(); match c { true => s.a.len(), false => a.len() }", 0);
    b.field("let a = s.a.clone(); a.len() + usize::from(c) + if c { s.b.len() } else { 0 }", 1);
    b.run();
}

#[test]
fn a_clone_of_a_field_in_a_loop_is_not_noted() {
    let mut b = Batch::new();
    b.field("let mut n = 0; for _ in 0..3 { n += s.a.clone().len(); } n", 0);
    b.field("let mut n = 0; while n < 3 { n += s.a.clone().len(); } n", 0);
    b.run();
}

#[test]
fn a_clone_of_a_field_then_a_read_of_the_whole_in_a_branch_is_not_noted() {
    let mut b = Batch::new();
    b.field("let a = s.a.clone(); if c { let t = s; return t.b.len(); } a.len()", 0);
    b.run();
}

#[test]
fn a_clone_of_a_field_while_a_borrow_of_it_is_still_used_is_not_noted() {
    let mut b = Batch::new();
    b.field("let r = &s.a; let a = s.a.clone(); a.len() + r.len()", 0);
    b.field("let r = &s; let a = s.a.clone(); a.len() + r.b.len()", 0);
    b.field("let r = &s.a; let q = r; let a = s.a.clone(); a.len() + q.len()", 0);
    b.field("let it = s.a.iter(); let a = s.a.clone(); a.len() + it.count()", 0);
    b.field("let first: Vec<&u8> = s.a.iter().collect(); let a = s.a.clone(); a.len() + first.len()", 0);
    b.run();
}

#[test]
fn a_clone_of_a_field_while_a_borrow_of_another_field_is_used_is_noted() {
    let mut b = Batch::new();
    b.field("let r = &s.b; let a = s.a.clone(); a.len() + r.len()", 1);
    b.field("let r = &s.b; let n = r.len(); let a = s.a.clone(); a.len() + n", 1);
    b.run();
}

#[test]
fn a_clone_of_a_field_after_a_borrow_that_is_dead_is_noted() {
    let mut b = Batch::new();
    b.field("let r = &s.a; let n = r.len(); let a = s.a.clone(); a.len() + n", 1);
    b.field("let r = &s.a; let owned: Vec<u8> = r.to_vec(); let a = s.a.clone(); a.len() + owned.len()", 1);
    b.field("let r = &s.a; let q = r.len() + 1; let a = s.a.clone(); a.len() + q", 1);
    b.run();
}

#[test]
fn a_value_that_holds_a_borrow_and_is_dropped_after_the_clone_is_a_read() {
    let mut b = Batch::new();
    b.field("let first: Vec<&u8> = s.a.iter().collect(); let a = s.a.clone(); a.len()", 0);
    b.field("let first: Vec<&u8> = s.b.iter().collect(); let a = s.a.clone(); a.len()", 1);
    b.run();
}

#[test]
fn a_clone_of_a_field_of_a_reference_or_a_type_with_a_destructor_is_not_noted() {
    let mut b = Batch::new();
    let by_reference = format!("{POINT}pub fn f(s: &S) -> usize {{ s.a.clone().len() }}");
    b.count(&by_reference, "s.a.clone()", CLONE, 0);
    let guarded = format!("{POINT}impl Drop for S {{ fn drop(&mut self) {{}} }}\npub fn f(s: S) -> usize {{ s.a.clone().len() }}");
    b.count(&guarded, "s.a.clone()", CLONE, 0);
    let nested = format!("pub struct T {{ pub s: S }}\n{POINT}impl Drop for S {{ fn drop(&mut self) {{}} }}\npub fn f(t: T) -> usize {{ t.s.a.clone().len() }}");
    b.count(&nested, "t.s.a.clone()", CLONE, 0);
    let outer = format!("pub struct T {{ pub s: S }}\nimpl Drop for T {{ fn drop(&mut self) {{}} }}\n{POINT}pub fn f(t: T) -> usize {{ t.s.a.clone().len() }}");
    b.count(&outer, "t.s.a.clone()", CLONE, 0);
    let plain = format!("pub struct T {{ pub s: S }}\n{POINT}pub fn f(t: T) -> usize {{ t.s.a.clone().len() }}");
    b.count(&plain, "t.s.a.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_of_a_field_through_a_raw_pointer_or_a_box_is_not_noted() {
    let mut b = Batch::new();
    let boxed = format!("{POINT}pub fn f(s: Box<S>) -> usize {{ s.a.clone().len() }}");
    b.count(&boxed, "s.a.clone()", CLONE, 0);
    b.run();
}

#[test]
fn a_clone_the_flow_does_not_order_like_the_source_is_not_noted() {
    let mut b = Batch::new();
    let closure = format!("{POINT}pub fn f(s: S) -> usize {{ let g = move || s.a.clone().len(); g() }}");
    b.count(&closure, "s.a.clone()", CLONE, 0);
    let nested = format!("{POINT}pub fn f(s: S) -> usize {{ fn g(s: S) -> usize {{ s.a.clone().len() }} g(s) }}");
    b.count(&nested, "s.a.clone()", CLONE, 1);
    let spread = format!("{POINT}pub fn f(s: S) -> S {{ S {{ a: s.a.clone(), ..s }} }}");
    b.count(&spread, "s.a.clone()", CLONE, 0);
    let in_macro = format!("{POINT}pub fn f(s: S) -> usize {{ vec![s.a.clone()].len() }}");
    b.count(&in_macro, "s.a.clone()", CLONE, 0);
    let block = format!("{POINT}pub fn f(s: S) -> usize {{ let b = unsafe {{ s.a.clone() }}; b.len() }}");
    b.count(&block, "s.a.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_clone_in_a_body_that_suspends_is_not_noted_by_the_flow() {
    let mut b = Batch::new();
    let suspending = format!("{POINT}pub async fn f(s: S) -> usize {{ s.a.clone().len() }}");
    b.count(&suspending, "s.a.clone()", CLONE, 0);
    let waiting = format!("{POINT}pub async fn f(s: S) -> usize {{ let a = s.a.clone(); std::future::ready(()).await; a.len() }}");
    b.count(&waiting, "s.a.clone()", CLONE, 0);
    b.run();
}

#[test]
fn a_clone_of_something_that_is_not_a_plain_place_is_not_noted_by_the_flow() {
    let mut b = Batch::new();
    let indexed = format!("{POINT}pub fn f(s: S, w: Vec<Vec<u8>>) -> usize {{ w[0].clone().len() + s.k as usize }}");
    b.count(&indexed, "w[0].clone()", CLONE, 0);
    let called = format!("{POINT}pub fn f(s: S) -> usize {{ make(&s).a.clone().len() }}\nfn make(s: &S) -> &S {{ s }}");
    b.count(&called, "make(&s).a.clone()", CLONE, 0);
    let qualified = format!("{POINT}mod m {{ pub static V: Vec<u8> = Vec::new(); }}\npub fn f() -> usize {{ m::V.clone().len() }}");
    b.count(&qualified, "m::V.clone()", CLONE, 0);
    b.run();
}

#[test]
fn a_clone_whose_copy_is_changed_in_place_is_not_noted_for_an_immutable_field_owner() {
    let mut b = Batch::new();
    b.field("s.a.clone().push(1); 0", 0);
    b.field("s.a.clone().len()", 1);
    b.run();
}

#[test]
fn a_clone_of_a_field_of_a_reference_or_copy_type_is_not_noted() {
    let mut b = Batch::new();
    let copy = format!("{POINT}pub fn f(s: S) -> u8 {{ s.k.clone() }}");
    b.count(&copy, "s.k.clone()", CLONE, 0);
    let reference = "pub struct R<'a> { pub a: &'a Vec<u8> }\npub fn f(r: R<'_>) -> usize { r.a.clone().len() }";
    b.count(reference, "r.a.clone()", CLONE, 0);
    b.run();
}

#[test]
fn a_clone_in_a_branch_of_the_flow_that_reads_the_field_again_later_is_not_noted() {
    let mut b = Batch::new();
    b.field("let a = if c { s.a.clone() } else { Vec::new() }; a.len() + s.a.len()", 0);
    b.field("let a = if c { s.a.clone() } else { Vec::new() }; a.len()", 1);
    b.run();
}

#[test]
fn an_overlapping_read_of_part_of_the_cloned_field_is_a_read() {
    let mut b = Batch::new();
    let nested = "pub struct T { pub x: Vec<u8>, pub y: Vec<u8> }\npub struct S { pub t: T, pub u: Vec<u8> }\npub fn f(s: S) -> usize { let a = s.t.clone(); a.x.len() + s.t.x.len() }\nimpl Clone for T { fn clone(&self) -> T { T { x: self.x.clone(), y: self.y.clone() } } }";
    b.count(nested, "s.t.clone()", CLONE, 0);
    let apart = "pub struct T { pub x: Vec<u8>, pub y: Vec<u8> }\npub struct S { pub t: T, pub u: Vec<u8> }\npub fn f(s: S) -> usize { let a = s.t.clone(); a.x.len() + s.u.len() }\nimpl Clone for T { fn clone(&self) -> T { T { x: self.x.clone(), y: self.y.clone() } } }";
    b.count(apart, "s.t.clone()", CLONE, 1);
    let inner = "pub struct T { pub x: Vec<u8>, pub y: Vec<u8> }\npub struct S { pub t: T, pub u: Vec<u8> }\npub fn f(s: S) -> usize { let a = s.t.x.clone(); a.len() + s.t.y.len() }";
    b.count(inner, "s.t.x.clone()", CLONE, 1);
    let outer = "pub struct T { pub x: Vec<u8>, pub y: Vec<u8> }\npub struct S { pub t: T, pub u: Vec<u8> }\npub fn f(s: S) -> usize { let a = s.t.x.clone(); let t = s.t; a.len() + t.y.len() }";
    b.count(outer, "s.t.x.clone()", CLONE, 0);
    b.run();
}

fn handed(callee: &str, call: &str) -> String {
    format!("{callee}\npub fn f() {{ let mut v = Vec::<u8>::new(); {call} }}")
}

#[test]
fn a_collection_handed_to_a_function_that_only_adds_to_it_is_never_read() {
    let mut b = Batch::new();
    let fill = "fn fill(out: &mut Vec<u8>) { out.push(1); out.extend([2]); }";
    b.collection(&handed(fill, "fill(&mut v);"), true);
    b.collection(&handed("fn fill(n: u8, out: &mut Vec<u8>) { out.push(n); }", "fill(1, &mut v);"), true);
    b.collection(&handed("mod m { pub fn fill(out: &mut Vec<u8>) { out.push(1); } }", "m::fill(&mut v);"), true);
    b.collection(&handed("struct W;\nimpl W { fn fill(&self, out: &mut Vec<u8>) { out.push(1); } }", "W.fill(&mut v);"), true);
    b.collection(&handed("struct W;\nimpl W { fn fill(out: &mut Vec<u8>) { out.push(1); } }", "W::fill(&mut v);"), true);
    b.collection(&handed("trait T { fn fill(&self, out: &mut Vec<u8>); }\nimpl T for u8 { fn fill(&self, out: &mut Vec<u8>) { out.push(1); } }", "1u8.fill(&mut v);"), true);
    b.collection(&handed("fn pairs(a: &mut Vec<u8>, out: &mut Vec<u8>) { out.push(1); }", "pairs(&mut Vec::new(), &mut v);"), true);
    b.collection(&handed("fn pairs(a: &mut Vec<u8>, out: &mut Vec<u8>) { a.push(1); out.len(); }", "pairs(&mut v, &mut Vec::new());"), true);
    b.run();
}

#[test]
fn a_collection_handed_to_a_function_that_reads_it_or_cannot_be_seen_is_read() {
    let mut b = Batch::new();
    b.collection(&handed("fn look(out: &mut Vec<u8>) -> usize { out.len() }", "look(&mut v);"), false);
    b.collection(&handed("fn mixed(out: &mut Vec<u8>) { out.push(1); out.pop(); }", "mixed(&mut v);"), false);
    b.collection(&handed("fn keep(out: &mut Vec<u8>) { out.push(1); drop(out); }", "keep(&mut v);"), false);
    b.collection(&handed("fn quiet(out: &mut Vec<u8>) { println!(\"{:?}\", out); out.push(1); }", "quiet(&mut v);"), false);
    b.collection(&handed("fn named(out: &mut Vec<u8>) { println!(\"{out:?}\"); out.push(1); }", "named(&mut v);"), false);
    b.collection(&handed("fn shadow(out: &mut Vec<u8>) { let out = 1u8; out.pow(2); }", "shadow(&mut v);"), false);
    b.collection(&handed("fn text(out: &mut String) { out.clear(); }", "text(&mut v);"), false);
    b.collection(&handed("fn shared(out: &Vec<u8>) -> usize { out.len() }", "shared(&mut v);"), false);
    b.collection(&handed("fn fill(out: &mut Vec<u8>) { out.push(1); }", "fill(&mut v); let r = &mut v;"), false);
    b.collection(&handed("fn fill(out: &mut Vec<u8>) { out.push(1); }", "fill(&v);"), false);
    b.collection(&handed("fn fill(out: &mut Vec<u8>) { out.push(1); }", "fill(v);"), false);
    b.collection(&handed("fn fill(out: &mut Vec<u8>) { out.push(1); }", "let c = |out: &mut Vec<u8>| out.push(1); c(&mut v);"), false);
    b.collection(&handed("struct W(Vec<u8>);", "let w = W(Vec::new()); let x = Some(&mut v);"), false);
    b.collection(&handed("trait T { fn fill(&self, out: &mut Vec<u8>); }\nimpl T for u8 { fn fill(&self, out: &mut Vec<u8>) { out.push(1); } }", "let t: &dyn T = &1u8; t.fill(&mut v);"), false);
    b.run();
}

#[test]
fn a_function_nested_in_a_function_is_read_on_its_own() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { fn g(v: Vec<u8>) -> usize { v.clone().len() } g(v) }";
    b.count(source, "v.clone()", CLONE, 2);
    b.run();
}

#[test]
fn a_clone_in_an_arm_before_the_guard_of_another_arm_is_left_to_the_flow() {
    let mut b = Batch::new();
    let source = "pub fn f(n: u8, v: Vec<u8>) -> Vec<u8> { match n { 0 => v.clone(), 1 if v.clone().is_empty() => Vec::new(), _ => Vec::new() } }";
    b.add(source, "v.clone()", 0, "v.clone()", CLONE, Want::Count(1));
    b.add(source, "v.clone()", 1, "v.clone()", CLONE, Want::Count(2));
    b.run();
}

#[test]
fn a_clone_in_a_const_block_is_not_noted() {
    let mut b = Batch::new();
    let source = "pub fn f(v: Vec<u8>) -> usize { let a = const { v.clone() }; a.len() }";
    b.count(source, "v.clone()", CLONE, 0);
    b.run();
}

#[test]
fn a_clone_of_a_binding_with_an_at_pattern_is_left_to_the_flow() {
    let mut b = Batch::new();
    let source = "pub fn f() -> usize { let v @ (_, _) = (vec![1u8], 2u8); v.clone().1 as usize }";
    b.count(source, "v.clone()", CLONE, 1);
    b.run();
}

#[test]
fn a_cloned_iterator_with_other_closures_or_methods_is_judged_by_its_closure() {
    let mut b = Batch::new();
    let by_ref = "pub fn f(v: &[String]) -> usize { v.iter().cloned().map(|ref s| s.len()).count() }";
    b.no(by_ref, "v.iter().cloned().map(|ref s| s.len())", ITER_CLONED);
    let unused = "pub fn f(v: &[String]) -> usize { v.iter().cloned().map(|s| 1).count() }";
    b.yes(unused, "v.iter().cloned().map(|s| 1)", ITER_CLONED);
    let copied = "pub fn f(v: &[u8]) -> usize { v.iter().copied().count() }";
    b.no(copied, "v.iter().copied().count()", ITER_CLONED);
    let by_ref = "pub fn f(v: &[String]) -> usize { v.iter().by_ref().count() }";
    b.no(by_ref, "v.iter().by_ref().count()", ITER_CLONED);
    let by_method = "pub fn f(v: &[String]) -> usize { v.iter().cloned().filter(|s| s.is_empty()).count() }";
    b.no(by_method, "v.iter().cloned().filter(|s| s.is_empty())", ITER_CLONED);
    b.run();
}

#[test]
fn a_standard_lock_is_told_from_a_type_that_is_only_named_like_it() {
    let mut b = Batch::new();
    let own = "pub struct RwLock;\nimpl RwLock { pub fn write(&self) -> Result<String, ()> { Ok(String::new()) } }\npub fn f(l: &RwLock) -> usize { let g = l.write().unwrap(); g.len() }";
    b.no(own, "l.write()", WRITE_LOCK);
    b.run();
}

#[test]
fn a_trait_name_inside_a_string_or_next_to_an_unrelated_comment_is_still_unused() {
    let mut b = Batch::new();
    let body = "pub fn f(out: &mut Vec<u8>) { out.write_all(b\"x\").unwrap(); }";
    let string = format!("use std::io::Write;\n{body}\npub const NAME: &str = \"Write\";");
    b.yes_in(&string, "use std::io::Write;", "std::io::Write", TRAIT_NAME);
    let comment = format!("use std::io::Write;\n// the bytes go out\n{body}");
    b.yes_in(&comment, "use std::io::Write;", "std::io::Write", TRAIT_NAME);
    b.run();
}

const SHAPES: &str = "fn to_array(v: &Vec<u8>) -> [u8; 2] { [1, 2] }\nfn to_pair(v: &Vec<u8>) -> (u8, u8) { (1, 2) }\nfn to_unit(v: &Vec<u8>) {}\nfn to_boxed(v: &Vec<u8>) -> Box<[u8]> { Box::new([]) }\nfn to_count(v: &Vec<u8>) -> usize { 1 }\nfn to_owned(v: &Vec<u8>) -> Vec<u8> { Vec::new() }\nfn to_view(v: &Vec<u8>) -> &[u8] { v }\nfn to_wrapper(v: &Vec<u8>) -> Option<&u8> { v.first() }\nfn to_text_view(v: &Vec<u8>) -> &str { \"\" }\n";

#[test]
fn a_value_made_from_a_borrow_holds_it_only_when_its_type_can_hold_one() {
    let mut b = Batch::new();
    let plain = [("to_array(r)", "x.len()"), ("to_pair(r)", "usize::from(x.0)"), ("to_unit(r)", "usize::from(x == ())"), ("to_boxed(r)", "x.len()"), ("to_count(r)", "x"), ("to_owned(r)", "x.len()")];
    for (call, user) in plain {
        b.flow(SHAPES, &format!("let r = &s.a; let x = {call}; let a = s.a.clone(); a.len() + {user}"), 1);
    }
    let holding = [("to_view(r)", "x.len()"), ("to_wrapper(r)", "x.map_or(0, |n| usize::from(*n))"), ("to_text_view(r)", "x.len()")];
    for (call, user) in holding {
        b.flow(SHAPES, &format!("let r = &s.a; let x = {call}; let a = s.a.clone(); a.len() + {user}"), 0);
    }
    b.run();
}

#[test]
fn a_clone_of_a_field_in_an_async_or_const_block_or_a_static_is_not_noted() {
    let mut b = Batch::new();
    b.flow("", "let g = async { s.a.clone().len() }; 0", 0);
    b.flow("", "let g = const { s.a.clone().len() }; g", 0);
    b.add("static V: Vec<u8> = Vec::new();\npub fn f() -> usize { V.clone().len() }", "V.clone()", 0, "V.clone()", CLONE, Want::Count(0));
    b.run();
}

#[test]
fn a_name_captured_in_a_format_string_in_each_spelling_keeps_the_syntax_walk_silent() {
    let mut b = Batch::new();
    for spelled in ["{v}", "{v:?}", "{v:>4}", "{v }"] {
        let source = format!("pub fn f(v: Vec<u8>) -> Vec<u8> {{ println!(\"{spelled}\"); v.clone() }}");
        b.count(&source, "v.clone()", CLONE, 1);
    }
    let other = "pub fn f(v: Vec<u8>, vv: u8, v_: u8) -> Vec<u8> { println!(\"{vv} {v_}\"); v.clone() }";
    b.count(other, "v.clone()", CLONE, 2);
    b.run();
}

#[test]
fn a_collection_with_an_at_pattern_is_not_read_as_a_plain_binding() {
    let mut b = Batch::new();
    b.collection(&collection("Vec::<u8>", "v.push(1);").replace("let mut v =", "let mut v @ _ ="), false);
    b.run();
}

#[test]
fn a_clone_in_the_condition_of_an_if_is_followed_by_the_clones_of_its_branches() {
    let mut b = Batch::new();
    let in_else = "pub fn f(v: Vec<u8>) -> usize { if v.clone().is_empty() { 0 } else { v.clone().len() } }";
    b.add(in_else, "v.clone()", 0, "v.clone()", CLONE, Want::Count(0));
    b.add(in_else, "v.clone()", 1, "v.clone()", CLONE, Want::Count(2));
    let in_then = "pub fn f(v: Vec<u8>) -> usize { if v.clone().is_empty() { v.clone().len() } else { 0 } }";
    b.add(in_then, "v.clone()", 0, "v.clone()", CLONE, Want::Count(0));
    b.add(in_then, "v.clone()", 1, "v.clone()", CLONE, Want::Count(2));
    b.run();
}
