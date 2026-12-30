//! `mutex-atomic` beside a `Condvar`. Each case is a file of its own, since a `wait` anywhere in the file counts.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckProvider, RuleBody};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::application::checks::RustCheckProvider;

/// The lines that the bundled rule reports on `source`.
fn lines(source: &str) -> Vec<usize> {
    let file = include_str!("../../resources/rules/rust/rust-idioms-strict.toml");
    let (_, row) = file.split_once("id = \"ward:rust/mutex-atomic\"").expect("the rule");
    let (_, body) = row.split_once("body = '''\n").expect("a body");
    let (body, _) = body.split_once("'''").expect("the end of the body");
    let factory = RustCheckProvider.checks().remove("rust-mutex-atomic").expect("the check");
    let BuiltCheck::Unit(check) = factory.create(&RuleBody::parse(body).expect("body")).expect("check") else {
        panic!("a unit check")
    };
    let unit = SourceUnit::new("src/lib.rs", AnalysisLanguage::Rust, source).expect("unit");
    let tree = RustFrontend.parse(&unit).tree;
    check.matches(&tree, &unit).iter().map(|hit| hit.span.expect("a span").start_line()).collect()
}

const TWO_FLAGS: &str = "struct Worker {\n    ready: Mutex<()>,\n    wake: Condvar,\n    stop: Mutex<bool>,\n}\n";

#[test]
fn a_flag_beside_another_mutex_is_reported() {
    assert_eq!(lines(TWO_FLAGS), [4]);
}

#[test]
fn the_flag_whose_guard_is_waited_on_is_left_alone_and_the_other_is_not() {
    let source = "struct Worker {\n    ready: Mutex<bool>,\n    wake: Condvar,\n    stop: Mutex<bool>,\n}\n\
        fn run(it: &Worker) {\n    let guard = it.ready.lock().unwrap();\n    let _held = it.wake.wait(guard);\n}\n";
    assert_eq!(lines(source), [4]);
    let chained = source.replace("wait(guard)", "wait_while(it.stop.lock().unwrap(), |on| !*on)");
    assert_eq!(lines(&chained), [2]);
}

#[test]
fn the_only_mutex_beside_a_condvar_is_left_alone_without_a_wait() {
    assert!(lines("struct Gate {\n    open: Mutex<bool>,\n    wake: Condvar,\n}\n").is_empty());
}

#[test]
fn a_static_pair_that_the_file_waits_on_is_left_alone() {
    let source = "static DONE: Mutex<bool> = Mutex::new(false);\nstatic WAKE: Condvar = Condvar::new();\n\
        fn run() {\n    let mut done = DONE.lock().unwrap();\n    done = WAKE.wait(done).unwrap();\n}\n";
    assert!(lines(source).is_empty());
    let unwaited = "static DONE: Mutex<bool> = Mutex::new(false);\nfn run() {}\n";
    assert_eq!(lines(unwaited), [1]);
}

#[test]
fn a_flag_in_a_tuple_with_its_condvar_is_left_alone() {
    for declaration in [
        "struct Shared {\n    pair: Arc<(Mutex<bool>, Condvar)>,\n}\n",
        "fn run(pair: Arc<(Mutex<bool>, Condvar)>) {}\n",
        "type Signal = Arc<(Mutex<bool>, Condvar)>;\n",
        "fn run(lock: Arc<Mutex<bool>>, wake: Arc<Condvar>) {}\n",
    ] {
        assert!(lines(declaration).is_empty(), "{declaration}");
    }
}

#[test]
fn a_condvar_of_the_project_is_not_the_one_of_std() {
    let source = "use crate::sync::Condvar;\nstruct Gate {\n    open: Mutex<bool>,\n    wake: Condvar,\n}\n";
    assert_eq!(lines(source), [3]);
}

#[test]
fn the_guard_of_a_wait_is_the_one_of_its_function() {
    let fields = "struct Worker {\n    open: Mutex<bool>,\n    count: Mutex<u32>,\n    wake: Condvar,\n}\n\
        fn mark(it: &Worker) {\n    let guard = it.count.lock().unwrap();\n}\n\
        fn run(it: &Worker) {\n    let guard = it.open.lock().unwrap();\n    let _held = it.wake.wait(guard);\n}\n";
    assert!(lines(fields).is_empty());
    let statics = "static READY: Mutex<bool> = Mutex::new(false);\nstatic OTHER: Mutex<bool> = Mutex::new(false);\n\
        static WAKE: Condvar = Condvar::new();\n\
        fn mark() {\n    let guard = OTHER.lock().unwrap();\n}\n\
        fn run() {\n    let mut guard = READY.lock().unwrap();\n    let _held = WAKE.wait(&mut guard);\n}\n";
    assert_eq!(lines(statics), [2]);
}

#[test]
fn a_wait_that_does_not_show_its_mutex_silences_the_rule() {
    let source = "struct Worker {\n    open: Mutex<bool>,\n    stop: Mutex<bool>,\n    wake: Condvar,\n}\n\
        fn run(it: &Worker) {\n    let mut guard = it.hold();\n    let _held = it.wake.wait(guard);\n}\n";
    assert!(lines(source).is_empty());
}

#[test]
fn a_static_flag_beside_a_condvar_that_nothing_waits_on_is_reported() {
    let source = "static ON: Mutex<bool> = Mutex::new(false);\nstatic WAKE: Condvar = Condvar::new();\n";
    assert_eq!(lines(source), [1]);
}

#[test]
fn a_renamed_condvar_is_the_one_of_std() {
    let source = "use std::sync::{Condvar as Signal, Mutex};\nstruct Gate {\n    open: Mutex<bool>,\n    wake: Signal,\n}\n";
    assert!(lines(source).is_empty());
}
