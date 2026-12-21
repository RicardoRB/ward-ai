//! The notes the compiler's facts give for the expression lints of #1280: casts, the methods of the
//! standard library, `drop`, a `&*value` argument and the `_` pattern, read from rust-analyzer.
use super::support::Probe;

#[test]
fn a_cast_of_a_fieldless_enum_gives_the_bits_its_discriminants_need() {
    let source = "enum Single { A } enum Wide { A = 1, B = 300 } enum Low { A = -1, B = 1 } enum Deep { A = -129, B = 2 } enum Zero { A = 0 }\n\
        fn f(a: Single, b: Wide, c: Low, d: Deep, e: Zero) { a as u8; b as u16; c as i8; d as i16; e as u8; }";
    let probe = Probe::new(source);
    assert_eq!(probe.notes("aasu8"), ["enum_cast_bits:0".to_owned()]);
    assert_eq!(probe.notes("basu16"), ["enum_cast_bits:9".to_owned()]);
    assert_eq!(probe.notes("casi8"), ["enum_cast_bits:1".to_owned()]);
    assert_eq!(probe.notes("dasi16"), ["enum_cast_bits:9".to_owned()]);
    assert_eq!(probe.notes("easu8"), ["enum_cast_bits:0".to_owned()]);
}

#[test]
fn a_cast_of_an_enum_that_carries_data_or_of_a_number_gives_no_bits() {
    let source = "enum Data { A(u8), B } fn f(d: Data, n: u32) { d as u8; n as u8; }";
    let probe = Probe::new(source);
    assert!(probe.notes("dasu8").iter().all(|note| !note.starts_with("enum_cast_bits")));
    assert!(probe.notes("nasu8").is_empty());
}

#[test]
fn a_pointer_cast_gives_the_alignments_of_both_pointees() {
    let source = "use std::ffi::c_void;\n\
        fn f(a: *const u8, b: *const c_void, c: *const u64) { a as *const u32; a as *const c_void; b as *const u8; c as *const u8; }\n\
        fn g(a: *const u8) { a as *const Missing; }";
    let probe = Probe::new(source);
    assert_eq!(probe.notes("aas*constu32"), ["ptr_cast_align:1:4".to_owned()]);
    assert_eq!(probe.notes("cas*constu8"), ["ptr_cast_align:8:1".to_owned()]);
    assert!(probe.notes("aas*constc_void").is_empty(), "a void pointer says nothing about the alignment");
    assert!(probe.notes("bas*constu8").is_empty(), "a void pointer says nothing about the alignment");
    assert!(probe.notes("aas*constMissing").is_empty(), "a type the analyzer does not know has no layout");
}

#[test]
fn a_pointer_that_is_cast_with_cast_gives_the_alignments_too() {
    let source = "fn f(a: *const u8, b: *const [u8; 3]) { a.cast::<u32>(); b.cast::<u16>(); }";
    let probe = Probe::new(source);
    assert_eq!(probe.notes("a.cast::<u32>()"), ["ptr_cast_align:1:4".to_owned()]);
    assert_eq!(probe.notes("b.cast::<u16>()"), ["ptr_cast_align:1:2".to_owned()]);
}

#[test]
fn a_cast_of_a_slice_pointer_gives_the_sizes_of_the_elements() {
    let source = "fn f(a: *const [u16], b: &[u32], c: *const [u8], d: &u32) { a as *const [u8]; b as *const [u8]; c as *const [u8]; d as *const u8; }";
    let probe = Probe::new(source);
    assert_eq!(probe.notes_with("aas*const[u8]", "slice_cast_size"), ["slice_cast_size:2:1".to_owned()]);
    assert_eq!(probe.notes_with("bas*const[u8]", "slice_cast_size"), ["slice_cast_size:4:1".to_owned()]);
    assert_eq!(probe.notes_with("cas*const[u8]", "slice_cast_size"), ["slice_cast_size:1:1".to_owned()]);
    assert!(probe.notes_with("das*constu8", "slice_cast_size").is_empty());
}

#[test]
fn a_library_method_is_marked_and_a_method_of_the_project_with_the_same_name_is_not() {
    let source = "use std::path::Path;\n\
        struct Mine; impl Mine { fn to_string(&self) -> u8 { 1 } fn cloned(&self) -> u8 { 1 } fn to_vec(&self) -> u8 { 1 } }\n\
        fn f(m: Mine, p: &Path, s: &[u8], i: std::slice::Iter<'_, u8>, n: u8) { m.to_string(); m.cloned(); m.to_vec(); p.to_path_buf(); s.to_vec(); i.cloned(); n.to_string(); n.abs(); }";
    let probe = Probe::new(source);
    assert!(!probe.has("m.to_string()", "std_method"));
    assert!(!probe.has("m.cloned()", "std_method"));
    assert!(!probe.has("m.to_vec()", "std_method"));
    assert!(probe.has("p.to_path_buf()", "std_method"), "a method of std");
    assert!(probe.has("s.to_vec()", "std_method"), "a method of alloc");
    assert!(probe.has("i.cloned()", "std_method"), "a method of core");
    assert!(probe.has("n.to_string()", "std_method"));
    assert!(!probe.has("n.abs()", "std_method"), "only a few methods are watched");
}

#[test]
fn a_cloned_of_references_to_copy_values_is_marked() {
    let source = "fn f(v: Vec<u8>, w: Vec<String>, mut x: Vec<u8>, o: Option<&u8>, p: Option<&mut u8>, q: Option<&String>, r: Option<u8>, v2: Vec<u8>) {\n\
        v.iter().cloned(); w.iter().cloned(); x.iter_mut().cloned(); o.cloned(); p.cloned(); q.cloned(); r.cloned(); v2.into_iter().cloned(); }\n\
        fn g(k: Vec<Missing>) { k.iter().cloned(); }";
    let probe = Probe::new(source);
    assert!(probe.has("v.iter().cloned()", "cloned_copy"));
    assert!(!probe.has("w.iter().cloned()", "cloned_copy"), "a String is not Copy");
    assert!(!probe.has("x.iter_mut().cloned()", "cloned_copy"), "an iterator of mutable references has no cloned");
    assert!(probe.has("o.cloned()", "cloned_copy"));
    assert!(probe.has("p.cloned()", "cloned_copy"), "an Option of a mutable reference has cloned");
    assert!(!probe.has("q.cloned()", "cloned_copy"));
    assert!(!probe.has("r.cloned()", "cloned_copy"), "an Option that holds no reference");
    assert!(!probe.has("k.iter().cloned()", "cloned_copy"), "an item the analyzer does not know");
    assert!(!probe.has("v2.into_iter().cloned()", "cloned_copy"), "items that are not references");
}

#[test]
fn a_flat_map_to_an_option_is_marked() {
    let source = "fn f(v: Vec<u8>) { v.iter().flat_map(|x| Some(*x)); v.iter().flat_map(|x| vec![*x]); }\n\
        fn g(v: Vec<u8>) { v.iter().flat_map(|x| Missing::make(x)); }";
    let probe = Probe::new(source);
    assert!(probe.has("v.iter().flat_map(|x|Some(*x))", "flat_map_option"));
    assert!(probe.has("v.iter().flat_map(|x|Some(*x))", "std_method"));
    assert!(!probe.has("v.iter().flat_map(|x|vec![*x])", "flat_map_option"));
    assert!(probe.has("v.iter().flat_map(|x|vec![*x])", "std_method"));
    assert!(!probe.has("v.iter().flat_map(|x|Missing::make(x))", "flat_map_option"));
}

#[test]
fn dropping_a_value_with_nothing_to_drop_is_marked() {
    let source = "use std::mem::{drop, forget};\n\
        struct Plain { n: u8 } struct Guard; impl Drop for Guard { fn drop(&mut self) {} } #[derive(Clone, Copy)] struct Small(u8);\n\
        fn f(p: Plain, g: Guard, s: String, r: &Plain, u: (), c: Small, m: Plain) {\n\
        drop(p); forget(m); drop(g); drop(s); drop(r); drop(u); drop(c); }\n\
        fn h(k: Missing) { drop(k); }";
    let probe = Probe::new(source);
    assert_eq!(probe.notes("drop(p)"), ["dropped_non_drop:drop".to_owned()]);
    assert_eq!(probe.notes("forget(m)"), ["dropped_non_drop:forget".to_owned()]);
    for silent in ["drop(g)", "drop(s)", "drop(r)", "drop(u)", "drop(c)", "drop(k)"] {
        assert!(probe.notes(silent).is_empty(), "{silent}");
    }
}

#[test]
fn a_drop_that_is_not_the_one_of_the_standard_library_is_not_marked() {
    let source = "struct Plain; fn drop<T>(_: T) {} mod mem { pub fn drop<T>(_: T) {} pub fn other<T>(_: T) {} }\n\
        fn f(a: Plain, b: Plain, c: Plain) { drop(a); mem::drop(b); mem::other(c); std::mem::drop(Plain); std::mem::swap(&mut 1, &mut 2); }";
    let probe = Probe::new(source);
    assert!(probe.notes("drop(a)").is_empty());
    assert!(probe.notes("mem::drop(b)").is_empty());
    assert!(probe.notes("mem::other(c)").is_empty());
    assert_eq!(probe.notes("std::mem::drop(Plain)"), ["dropped_non_drop:drop".to_owned()]);
}

#[test]
fn a_deref_borrow_given_where_the_exact_reference_is_taken_is_marked() {
    let source = "struct S; impl S { fn m(&self, k: u8, x: &u8) {} fn assoc(a: u8, x: &u8) {} }\n\
        fn take(x: &u8) {} fn two(k: u8, x: &u8) {} fn generic<T>(x: &T) {} fn imp(x: &impl std::fmt::Debug) {}\n\
        fn f(b1: Box<u8>, b2: Box<u8>, b3: Box<u8>, b4: Box<u8>, b5: Box<u8>, b6: Box<u8>, b7: Box<u8>, b8: Box<u8>, b9: Box<u8>, r: &u8, s: S, v: Vec<u8>) {\n\
        take(&*b1); two(1, &*b2); take(&*r); generic(&*b3); imp(&*b4); s.m(1, &*b5); S::assoc(1, &*b6); S::m(&s, 1, &*b7);\n\
        let a: &u8 = &*b8; let c: &u16 = &*b9; let d = &*v; }";
    let probe = Probe::new(source);
    for marked in ["&*b1", "&*b2", "&*b5", "&*b6", "&*b7", "&*b8"] {
        assert!(probe.has(marked, "auto_deref_argument"), "{marked}");
    }
    for silent in ["&*b3", "&*b4", "&*r", "&*b9", "&*v"] {
        assert!(!probe.has(silent, "auto_deref_argument"), "{silent}");
    }
}
