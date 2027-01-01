//! The facts read from rust-analyzer's semantic model (#1276): an import nothing uses, an item of
//! the crate nothing uses and a `.clone()` of a `Copy` value.
use super::support::Probe;
use ward_analysis_api::domain::types::Resolved;

fn resolved_in(files: &[(&str, &str)], at: &str, wanted: &str) -> Vec<Resolved> {
    Probe::of(files, at).facts(wanted).into_iter().flat_map(|found| found.more.resolved.clone()).collect()
}

fn marks(probe: &Probe, wanted: &str, fact: &Resolved) -> bool {
    probe.facts(wanted).iter().any(|found| found.more.resolved.contains(fact))
}

fn unused_import(source: &str, wanted: &str) -> bool {
    marks(&Probe::new(source), wanted, &Resolved::UnusedImport)
}

fn unused_item(source: &str, wanted: &str) -> bool {
    marks(&Probe::new(source), wanted, &Resolved::UnusedItem)
}

#[test]
fn an_import_nothing_uses_is_marked() {
    assert!(unused_import("use std::rc::Rc;\nfn f() {}\n", "std::rc::Rc"));
    assert!(!unused_import("use std::rc::Rc;\nfn f(_x: Rc<u8>) {}\n", "std::rc::Rc"));
    assert!(unused_import("use std::collections::HashMap;\nuse std::rc::Rc;\nfn f(_x: Rc<u8>) {}\n", "std::collections::HashMap"));
}

#[test]
fn only_the_names_of_a_group_that_nothing_uses_are_marked() {
    let probe = Probe::new("use std::{rc::Rc, cell::Cell};\nfn f(_x: Rc<u8>) {}\n");
    assert!(marks(&probe, "cell::Cell", &Resolved::UnusedImport));
    assert!(!marks(&probe, "rc::Rc", &Resolved::UnusedImport));
    assert!(!marks(&probe, "std::{rc::Rc,cell::Cell}", &Resolved::UnusedImport), "the group itself is never marked");
}

#[test]
fn an_import_that_is_a_glob_a_re_export_or_allowed_is_not_marked() {
    let source = "use std::rc::*;\npub use std::cell::Cell;\n#[allow(unused_imports)] use std::sync::Arc;\n#[expect(unused_imports)] use std::sync::Mutex;\nuse std::collections::HashMap as _;\n#[cfg(test)] use std::collections::BTreeMap;\npub(crate) use std::collections::BTreeSet;\nuse missing::Thing;\n";
    let probe = Probe::new(source);
    for wanted in ["std::rc::*", "std::cell::Cell", "std::sync::Arc", "std::sync::Mutex", "std::collections::HashMap", "std::collections::BTreeMap", "std::collections::BTreeSet", "missing::Thing"] {
        assert!(!marks(&probe, wanted, &Resolved::UnusedImport), "{wanted}");
    }
}

#[test]
fn a_renamed_import_is_used_by_its_new_name() {
    assert!(unused_import("use std::rc::Rc as Shared;\nfn f() {}\n", "std::rc::RcasShared"));
    assert!(!unused_import("use std::rc::Rc as Shared;\nfn f(_x: Shared<u8>) {}\n", "std::rc::RcasShared"));
}

#[test]
fn an_import_of_a_trait_is_never_decided_from_names() {
    assert!(!unused_import("use std::fmt::Write;\nfn f() {}\n", "std::fmt::Write"));
}

#[test]
fn an_import_used_in_a_module_below_is_used() {
    let used = Probe::new("use std::rc::Rc;\nmod inner { use super::Rc; pub fn f(_x: Rc<u8>) {} }\n");
    assert!(!marks(&used, "std::rc::Rc", &Resolved::UnusedImport));
    assert!(!marks(&used, "super::Rc", &Resolved::UnusedImport));
    let unused = Probe::new("use std::rc::Rc;\nmod inner { use super::Rc; }\n");
    assert!(marks(&unused, "super::Rc", &Resolved::UnusedImport));
    assert!(!marks(&unused, "std::rc::Rc", &Resolved::UnusedImport), "the import below names it, though nothing uses that");
}

#[test]
fn an_import_of_an_alias_is_not_decided_from_names() {
    let source = "mod a { pub fn x() {} pub use self::x as y; }\nuse a::y;\nfn f() {}\n";
    assert!(!unused_import(source, "a::y"));
}

#[test]
fn an_import_whose_name_an_attribute_or_a_macro_spells_is_used() {
    let attribute = "use std::rc::Rc;\n#[mystery(Rc)]\nstruct S;\n";
    assert!(!unused_import(attribute, "std::rc::Rc"));
    let call = "use std::rc::Rc;\nfn f() { mystery!(Rc); }\n";
    assert!(!unused_import(call, "std::rc::Rc"));
    let definition = "use std::rc::Rc;\nmacro_rules! make { () => { Rc::new(1) }; }\n";
    assert!(!unused_import(definition, "std::rc::Rc"));
    let expanded = "use std::rc::Rc;\nfn f() { let _ = vec![1u8]; }\n";
    assert!(unused_import(expanded, "std::rc::Rc"), "a macro that expands hides nothing");
}

#[test]
fn an_import_whose_name_an_included_file_spells_is_used() {
    let files = [("src/lib.rs", "use std::rc::Rc;\ninclude!(\"parts/body.rs\");\n"), ("src/parts/body.rs", "fn f(_x: Rc<u8>) {}\n")];
    assert!(!resolved_in(&files, "src/lib.rs", "std::rc::Rc").contains(&Resolved::UnusedImport));
    let nested = [("src/lib.rs", "use std::rc::Rc;\ninclude!(\"a.rs\");\n"), ("src/a.rs", "include!(\"../src/b.rs\");\n"), ("src/b.rs", "fn f(_x: Rc<u8>) {}\n")];
    assert!(!resolved_in(&nested, "src/lib.rs", "std::rc::Rc").contains(&Resolved::UnusedImport));
    let other = [("src/lib.rs", "use std::rc::Rc;\ninclude!(\"a.rs\");\n"), ("src/a.rs", "fn f() {}\n")];
    assert!(resolved_in(&other, "src/lib.rs", "std::rc::Rc").contains(&Resolved::UnusedImport));
}

#[test]
fn a_private_item_nothing_names_is_marked_on_its_name() {
    let source = "fn dead() {}\nstruct Dead;\nenum Gone { A }\nconst LOST: u8 = 1;\nstatic ALONE: u8 = 1;\nfn used() {}\nstruct Used;\nenum Kept { A }\nconst FOUND: u8 = 1;\nstatic HERE: u8 = 1;\n\
        pub fn main_like() { used(); let _ = Used; let _ = Kept::A; let _ = FOUND; let _ = HERE; }\n";
    let probe = Probe::new(source);
    for dead in ["dead", "Dead", "Gone", "LOST", "ALONE"] {
        assert!(marks(&probe, dead, &Resolved::UnusedItem), "{dead}");
    }
    for live in ["used", "Used", "Kept", "FOUND", "HERE"] {
        assert!(!marks(&probe, live, &Resolved::UnusedItem), "{live}");
    }
}

#[test]
fn an_item_that_is_public_an_entry_or_marked_is_not_marked() {
    let source = "pub fn open() {}\npub struct Open;\nfn main() {}\nfn _quiet() {}\n#[allow(dead_code)] fn allowed() {}\n#[expect(dead_code)] fn expected() {}\n#[test] fn check() {}\n#[no_mangle] fn symbol() {}\n#[export_name = \"s\"] fn named() {}\n#[used] static KEPT: u8 = 1;\n#[cfg(test)] fn only_tests() {}\n#[proc_macro] fn expand() {}\n";
    let probe = Probe::new(source);
    for wanted in ["open", "Open", "main", "_quiet", "allowed", "expected", "check", "symbol", "named", "KEPT", "only_tests", "expand"] {
        assert!(!marks(&probe, wanted, &Resolved::UnusedItem), "{wanted}");
    }
    assert!(unused_item("pub(crate) fn limited() {}\n", "limited"));
    assert!(unused_item("pub(super) struct Limited;\n", "Limited"));
}

#[test]
fn a_function_that_only_calls_itself_is_dead_and_a_method_is_never_marked() {
    assert!(unused_item("fn again(n: u8) { if n > 0 { again(n - 1); } }\n", "again"));
    let source = "struct S; trait T { fn declared(); const C: u8; }\nimpl S { fn method(&self) {} const OWN: u8 = 1; }\npub fn go(s: S) { s.method(); }\n";
    let probe = Probe::new(source);
    for wanted in ["method", "declared", "OWN", "C"] {
        assert!(!marks(&probe, wanted, &Resolved::UnusedItem), "{wanted}");
    }
}

#[test]
fn an_item_another_file_or_a_shorthand_field_uses_is_not_marked() {
    let files = [("src/lib.rs", "mod other; fn helper() {}\npub fn go() { other::run(); }\n"), ("src/other.rs", "pub fn run() { super::helper(); }\n")];
    assert!(!resolved_in(&files, "src/lib.rs", "helper").contains(&Resolved::UnusedItem));
    let shorthand = "struct Hooks { open: fn() }\nfn open() {}\npub fn make() -> Hooks { Hooks { open } }\n";
    assert!(!unused_item(shorthand, "open"));
    let long = "struct Hooks { open: fn() }\nfn open() {}\nfn other() {}\npub fn make() -> Hooks { Hooks { open: other } }\n";
    assert!(unused_item(long, "open"));
}

#[test]
fn an_item_in_code_the_build_leaves_out_is_not_marked() {
    let probe = Probe::new("#[cfg(any())] mod off { fn dead() {} }\n#[cfg(any())] fn off_fn() { fn nested() {} }\n");
    assert!(!marks(&probe, "dead", &Resolved::UnusedItem));
    assert!(!marks(&probe, "nested", &Resolved::UnusedItem));
    assert!(unused_item("fn outer() { fn inner() {} }\n", "inner"));
}

#[test]
fn an_item_a_name_in_an_attribute_or_a_macro_uses_is_not_marked() {
    assert!(!unused_item("fn hidden() {}\n#[mystery(hidden)]\nstruct S;\n", "hidden"));
    assert!(!unused_item("fn hidden() {}\nfn f() { mystery!(hidden); }\n", "hidden"));
    assert!(unused_item("fn hidden() {}\nfn f() { let _ = vec![1u8]; }\n", "hidden"));
}

#[test]
fn a_clone_of_a_copy_value_is_marked() {
    let source = "#[derive(Clone, Copy)] struct P(u8); #[derive(Clone)] struct Q(String);\n\
        fn f(a: u8, r: &u8, rr: &&u8, p: P, q: Q, s: &String, m: Missing, mut b: u8) {\n\
        a.clone(); r.clone(); rr.clone(); p.clone(); q.clone(); s.clone(); m.clone(); b.clone_from(&a); Clone::clone(&a); }";
    let probe = Probe::new(source);
    let marked = |wanted: &str| probe.facts(wanted).iter().any(|found| found.more.resolved.contains(&Resolved::CloneOnCopy));
    assert!(marked("a.clone()"));
    assert!(marked("r.clone()"));
    assert!(marked("rr.clone()"));
    assert!(marked("p.clone()"));
    assert!(!marked("q.clone()"));
    assert!(!marked("s.clone()"));
    assert!(!marked("m.clone()"));
    assert!(!marked("b.clone_from(&a)"));
}

#[test]
fn a_clone_method_that_is_not_the_one_of_clone_is_not_marked() {
    let source = "#[derive(Clone, Copy)] struct Z; impl Z { fn clone(&self) -> u8 { 1 } }\nfn f(z: Z) { z.clone(); }";
    let probe = Probe::new(source);
    assert!(probe.facts("z.clone()").iter().all(|found| found.more.resolved.is_empty()));
}
