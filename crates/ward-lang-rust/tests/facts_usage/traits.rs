use super::{Batch, NEEDLESS_BORROW, REACHED_DEPTH, SHARED_RECEIVER, TOO_DEEP, TRAIT_NAME, notes, notes_in};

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
