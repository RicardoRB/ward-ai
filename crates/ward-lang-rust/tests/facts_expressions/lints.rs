//! The notes the compiler's facts give for the expression lints of #1281 and #1282, read from
//! rust-analyzer: steps over zero-sized pointees, conversions that cannot fail, patterns matched
//! through references, large errors, renamed parameters, transmutes, `to_owned` of aggregates,
//! captured paths and the parameters a function needlessly takes by value or as `&mut`.
use super::support::Probe;

#[test]
fn a_step_over_a_pointer_to_a_zero_sized_type_is_marked() {
    let source = "use std::ptr::NonNull;\n\
        fn f(a: *const (), b: *mut (), c: *const u8, d: NonNull<()>, e: NonNull<u8>, h: *const [u8; 0]) {\n\
        a.add(1); a.sub(1); a.offset(1); a.wrapping_add(1); a.wrapping_sub(1); a.wrapping_offset(1); b.add(2); c.add(3); d.add(4); e.add(5); a.byte_add(1); a.eq(&a); h.add(7); a.is_null(); }";
    let probe = Probe::new(source);
    for marked in ["a.add(1)", "a.sub(1)", "a.offset(1)", "a.wrapping_add(1)", "a.wrapping_sub(1)", "a.wrapping_offset(1)", "b.add(2)", "d.add(4)", "h.add(7)"] {
        assert!(probe.has(marked, "zst-pointee"), "{marked}");
    }
    for silent in ["c.add(3)", "e.add(5)", "a.is_null()", "a.byte_add(1)", "a.eq(&a)"] {
        assert!(!probe.has(silent, "zst-pointee"), "{silent}");
    }
}

#[test]
fn a_conversion_into_a_type_that_has_from_for_the_source_is_infallible() {
    let source = "fn f(a: u32, b: u64, c: i32, d: u8) {\n\
        let _: Result<u64, _> = a.try_into(); let _: Result<u32, _> = b.try_into(); let _: Result<u64, _> = c.try_into(); let _: Result<u32, _> = d.try_into();\n\
        let _ = u64::try_from(a); let _ = u32::try_from(b); let _ = u64::try_from(c); let _ = u64::try_from(b); \n\
        let _: Result<u64, _> = TryInto::try_into(a); let _: Result<u32, _> = TryInto::try_into(b); }";
    let probe = Probe::new(source);
    let marked = |wanted: &str| probe.has(wanted, "infallible-conversion");
    assert!(marked("a.try_into()"));
    assert!(!marked("b.try_into()"));
    assert!(!marked("c.try_into()"));
    assert!(marked("d.try_into()"));
    assert!(marked("u64::try_from(a)"));
    assert!(!marked("u32::try_from(b)"));
    assert!(!marked("u64::try_from(c)"));
    assert!(!marked("u64::try_from(b)"), "the same type is left to another lint");
    assert!(marked("TryInto::try_into(a)"));
    assert!(!marked("TryInto::try_into(b)"));
}

#[test]
fn a_conversion_of_a_trait_of_the_project_is_not_the_standard_one() {
    let source = "trait TryFrom<T> { fn try_from(v: T) -> Result<u64, ()>; } struct S; impl TryFrom<u32> for S { fn try_from(v: u32) -> Result<u64, ()> { Ok(1) } }\n\
        trait TryInto { fn try_into(self) -> Result<u64, ()>; } impl TryInto for u32 { fn try_into(self) -> Result<u64, ()> { Ok(1) } }\n\
        fn f(a: u32) { S::try_from(a); a.try_into(); }";
    let probe = Probe::new(source);
    assert!(!probe.has("S::try_from(a)", "infallible-conversion"));
    assert!(!probe.has("a.try_into()", "infallible-conversion"));
}

#[test]
fn a_pattern_matched_through_a_reference_the_code_does_not_write_is_marked() {
    let source = "enum E { A(u8), B { x: u8 }, C, Cc } use E::Cc as Unit; const K: u8 = 1; struct U;\n\
        fn f(o: &Option<u8>, m: &mut Option<u8>, t: &(u8, u8), s: &[u8], e: &E, n: &u8, v: Option<u8>, u: &U) {\n\
        match o { Some(a) => {} None => {} }\n\
        match m { Some(b) => {} None => {} }\n\
        match t { (c, d) => {} }\n\
        match s { [h, ..] => {} _ => {} }\n\
        match e { E::B { x } => {} E::C => {} E::A(i) => {} }\n\
        match v { Some(w) => {} None => {} }\n\
        match e { Unit => {} _ => {} }\n\
        match n { K => {} _ => {} }\n\
        match n { 1..=2 => {} _ => {} }\n\
        match n { 1 => {} _ => {} }\n\
        match e { E::C => {} _ => {} } }";
    let probe = Probe::new(source);
    let kinds = |wanted: &str| probe.notes(wanted).into_iter().filter(|note| note.starts_with("pattern:")).collect::<Vec<_>>();
    assert_eq!(kinds("Some(a)"), ["pattern:ref"]);
    assert_eq!(kinds("Some(b)"), ["pattern:ref-mut"]);
    assert_eq!(kinds("(c,d)"), ["pattern:ref"]);
    assert_eq!(kinds("[h,..]"), ["pattern:ref"]);
    assert_eq!(kinds("E::B{x}"), ["pattern:ref"]);
    assert_eq!(kinds("E::A(i)"), ["pattern:ref"]);
    assert!(kinds("Some(w)").is_empty(), "the value is not a reference");
    assert_eq!(kinds("Unit"), ["pattern:ref"], "a name that spells a unit variant");
    assert!(kinds("K").is_empty());
    assert_eq!(kinds("1..=2"), ["pattern:ref"]);
    assert_eq!(kinds("1"), ["pattern:ref"]);
    assert_eq!(kinds("E::C").len(), 2, "a path pattern, in both matches on a reference");
    assert!(kinds("a").is_empty(), "a plain binding is no pattern of a shape");
}

#[test]
fn a_ref_binding_of_a_reference_is_marked() {
    let source = "fn f(r: &u8, n: u8, m: &mut u8) { let ref a = r; let ref b = n; let ref mut c = r; let ref d = m; let x = r; }";
    let probe = Probe::new(source);
    assert!(probe.has("refa", "ref-binding-to-reference"));
    assert!(!probe.has("refb", "ref-binding-to-reference"));
    assert!(!probe.has("refmutc", "ref-binding-to-reference"));
    assert!(!probe.has("refd", "ref-binding-to-reference"), "a mutable reference is no shared one");
    assert!(!probe.has("x", "ref-binding-to-reference"));
}

#[test]
fn the_error_of_a_result_is_large_from_128_bytes() {
    let source = "fn big() -> Result<(), [u8; 200]> { Ok(()) }\n\
        fn edge() -> Result<(), [u8; 128]> { Ok(()) }\n\
        fn small() -> Result<(), [u8; 127]> { Ok(()) }\n\
        fn plain() -> [u8; 200] { [0; 200] }\n\
        fn mapped() -> std::collections::HashMap<u8, [u8; 200]> { Default::default() }\n\
        fn unknown() -> Result<(), Missing> { Ok(()) }";
    let probe = Probe::new(source);
    let large = |wanted: &str| probe.notes(wanted).into_iter().filter(|note| note.starts_with("large-error:")).collect::<Vec<_>>();
    assert_eq!(large("Result<(),[u8;200]>"), ["large-error:200"]);
    assert_eq!(large("Result<(),[u8;128]>"), ["large-error:128"]);
    assert!(large("Result<(),[u8;127]>").is_empty());
    assert!(large("[u8;200]").is_empty());
    assert!(large("std::collections::HashMap<u8,[u8;200]>").is_empty());
    assert!(large("Result<(),Missing>").is_empty());
}

#[test]
fn a_renamed_parameter_of_a_trait_method_gives_the_name_of_the_trait() {
    let source = "trait Tr { fn m(&self, value: u8, other: u8, _skip: u8); fn n(&self, a: u8); }\n\
        struct S; impl Tr for S { fn m(&self, input: u8, other: u8, _ignored: u8) {} fn n(&self, _: u8) {} }\n\
        struct F; impl From<u8> for F { fn from(number: u8) -> F { F } }\n\
        impl std::str::FromStr for F { type Err = (); fn from_str(text: &str) -> Result<F, ()> { Ok(F) } }\n\
        impl F { fn own(&self, anything: u8) {} }";
    let probe = Probe::new(source);
    let renamed = |wanted: &str| probe.notes(wanted).into_iter().filter(|note| note.starts_with("renamed-param:")).collect::<Vec<_>>();
    assert_eq!(renamed("input"), ["renamed-param:value"]);
    assert!(renamed("other").is_empty());
    assert!(renamed("_ignored").is_empty());
    assert!(renamed("number").is_empty(), "From names its parameter as the code likes");
    assert!(renamed("text").is_empty(), "FromStr names its parameter as the code likes");
    assert!(renamed("anything").is_empty());
}

#[test]
fn a_user_trait_named_from_does_not_free_the_names_of_its_parameters() {
    let source = "trait From<T> { fn from(value: T) -> Self; } struct S; impl From<u8> for S { fn from(number: u8) -> S { S } }";
    let probe = Probe::new(source);
    assert_eq!(probe.notes("number").into_iter().filter(|note| note.starts_with("renamed-param:")).collect::<Vec<_>>(), ["renamed-param:value"]);
}

#[test]
fn the_parameters_of_a_call_that_name_a_type_parameter_are_marked() {
    let source = "fn generic<T>(a: u8, b: T, c: Vec<T>) {} fn imp(a: u8, b: impl Copy) {} fn open(a: u8, b: Missing) {} fn plain(a: u8, b: u16) {}\n\
        fn f() { generic(1, 2, vec![3]); imp(1, 2); open(1, 2); plain(1, 2); }";
    let probe = Probe::new(source);
    assert_eq!(probe.call_notes("generic(1,2,vec![3])"), ["generic-param:1", "generic-param:2"]);
    assert_eq!(probe.call_notes("imp(1,2)"), ["generic-param:1"]);
    assert_eq!(probe.call_notes("open(1,2)"), ["generic-param:1"]);
    assert!(probe.call_notes("plain(1,2)").is_empty());
}

#[test]
fn a_method_of_a_trait_names_the_trait_in_its_call() {
    let source = "mod shapes { pub trait Area { fn area(&self) -> u8; } } struct S; impl shapes::Area for S { fn area(&self) -> u8 { 1 } } impl S { fn own(&self) {} }\n\
        fn f(s: S) { shapes::Area::area(&s); s.own(); s.clone_from(&S); }";
    let probe = Probe::new(source);
    let named = |wanted: &str| probe.call_notes(wanted).into_iter().filter(|note| note.starts_with("trait-fn:")).collect::<Vec<_>>();
    assert_eq!(named("shapes::Area::area(&s)"), ["trait-fn:app::shapes::Area"]);
    assert!(named("s.own()").is_empty());
}

#[test]
fn a_transmute_between_types_whose_layout_is_not_defined_is_marked() {
    let source = "use std::mem::transmute;\n\
        struct Plain { a: u8, b: u32 } #[repr(C)] struct Fixed { a: u8, b: u32 } #[repr(transparent)] struct Wrap(u32); #[repr(u8)] enum Tag { A, B } enum Free { A, B }\n\
        fn f<T: Copy>(p: Plain, c: Fixed, w: Wrap, t: Tag, e: Free, n1: u32, n2: u32, n3: u32, n4: u32, x: [Plain; 2], g: T, o: Option<Plain>, b: Box<Plain>) {\n\
        unsafe { let _: Fixed = transmute(p); let _: u32 = transmute(w); let _: [u8; 8] = transmute(c); let _: u8 = transmute(t); let _: u8 = transmute(e);\n\
        let _: [u8; 16] = transmute(x); let _: u32 = transmute(n1); let _: Plain = transmute(g); let _: (u8, u8) = transmute(n2); let _: [u8; 8] = transmute(o);\n\
        let _: usize = transmute(b); let _: Plain = std::mem::transmute(n3); let _: Plain = std::intrinsics::transmute(n4); } }\n\
        fn h(m: Missing) { unsafe { let _: u32 = transmute(m); } }";
    let probe = Probe::new(source);
    let marked = |wanted: &str| probe.has(wanted, "transmute:undefined-repr");
    assert!(marked("transmute(p)"), "to a struct with no representation");
    assert!(!marked("transmute(w)"), "a transparent struct");
    assert!(!marked("transmute(c)"), "a C struct to an array of bytes");
    assert!(!marked("transmute(t)"), "an enum with an integer representation");
    assert!(marked("transmute(e)"), "an enum with no representation");
    assert!(marked("transmute(x)"), "an array of such structs");
    assert!(!marked("transmute(n1)"), "the same type on both sides");
    assert!(marked("transmute(n2)"), "a tuple has no defined layout");
    assert!(!marked("transmute(g)"), "a type parameter");
    assert!(!marked("transmute(o)"), "an Option has a promised layout");
    assert!(!marked("transmute(b)"), "a Box has a promised layout");
    assert!(!marked("transmute(m)"), "a type the analyzer does not know");
    assert!(marked("std::mem::transmute(n3)"));
    assert!(marked("std::intrinsics::transmute(n4)"));
}

#[test]
fn a_transmute_of_a_function_of_the_project_or_with_other_arguments_is_not_marked() {
    let source = "struct Plain { a: u8, b: u32 }\n\
        mod mine { pub unsafe fn transmute<T, U>(v: T) -> U { loop {} } }\n\
        fn f(n: u32, p: Plain) { unsafe { let _: Plain = mine::transmute(n); let _: u32 = std::mem::transmute(p.b); let _: Plain = std::mem::transmute_copy(&n); let _: Plain = std::mem::transmute(n); } }";
    let probe = Probe::new(source);
    assert!(!probe.has("mine::transmute(n)", "transmute:undefined-repr"));
    assert!(!probe.has("std::mem::transmute(p.b)", "transmute:undefined-repr"), "the same type on both sides");
    assert!(probe.has("std::mem::transmute(n)", "transmute:undefined-repr"));
}

#[test]
fn a_to_owned_of_an_aggregate_that_is_not_copy_is_an_implicit_clone() {
    let source = "fn f(a: &[String; 2], b: &(String, u8), c: &[u8; 2], d: &String, e: &str) {\n\
        a.to_owned(); b.to_owned(); c.to_owned(); d.to_owned(); e.to_owned(); }\n\
        fn g(h: &[Missing; 1]) { h.to_owned(); }";
    let probe = Probe::new(source);
    for marked in ["a.to_owned()", "b.to_owned()"] {
        assert!(probe.has(marked, "std_method") && probe.has(marked, "implicit-clone:aggregate"), "{marked}");
    }
    for silent in ["c.to_owned()", "d.to_owned()", "e.to_owned()", "h.to_owned()"] {
        assert!(!probe.has(silent, "implicit-clone:aggregate"), "{silent}");
    }
}

#[test]
fn a_to_owned_of_a_method_of_the_project_is_not_an_implicit_clone() {
    let source = "trait Mine { fn to_owned(&self) -> Self; } impl Mine for [String; 2] { fn to_owned(&self) -> Self { [String::new(), String::new()] } }\n\
        fn f(a: [String; 2]) { Mine::to_owned(&a); a.to_owned(); }";
    let probe = Probe::new(source);
    assert!(!probe.has("a.to_owned()", "implicit-clone:aggregate"));
}

#[test]
fn a_format_string_that_captures_a_path_names_it() {
    let source = "use std::path::{Path, PathBuf}; use std::ffi::{OsStr, OsString};\n\
        fn f(p: PathBuf, q: &Path, o: OsString, r: &OsStr, s: String, n: u8) {\n\
        println!(\"{p:?}\"); println!(\"{q}\"); println!(\"{o:?} {r:?}\"); println!(\"{s} {n}\"); println!(\"{{p}}\"); let _ = format!(\"{p}\"); let _ = String::from(\"{p}\"); }";
    let probe = Probe::new(source);
    let paths = |wanted: &str| {
        let mut found = probe.notes_with(wanted, "captured-path:");
        found.dedup();
        found
    };
    assert_eq!(paths("println!(\"{p:?}\");"), ["captured-path:p"]);
    assert_eq!(paths("println!(\"{q}\");"), ["captured-path:q"]);
    assert_eq!(paths("println!(\"{o:?} {r:?}\");"), ["captured-path:o", "captured-path:r"]);
    assert!(paths("println!(\"{s} {n}\");").is_empty());
    assert!(paths("println!(\"{{p}}\");").is_empty());
    assert_eq!(paths("format!(\"{p}\")"), ["captured-path:p"]);
    assert!(paths("String::from(\"{p}\")").is_empty());
}

/// The `needless-pass` notes of the parameter `wanted` of the source.
fn pass(probe: &Probe, wanted: &str) -> Vec<String> {
    probe.notes_with(wanted, "needless-pass:")
}

#[test]
fn a_parameter_the_body_only_reads_is_better_borrowed() {
    let source = "struct Owned { n: u32, v: Vec<u8> } #[derive(Clone, Copy)] struct Small(u8);\n\
        fn mutable(v: &mut Vec<u8>) -> usize { v.len() }\n\
        fn mutating(w: &mut Vec<u8>) { w.push(1); }\n\
        fn by_value(o: Owned) -> u32 { o.n }\n\
        fn consuming(c: Owned) -> Vec<u8> { c.v }\n\
        fn copyable(s: Small) -> u8 { s.0 }\n\
        fn library(m: Option<u8>, r: Result<u8, u8>, x: Box<u8>) -> u8 { 1 }\n\
        fn borrowed(b: &Owned) -> u32 { b.n }\n\
        fn mutable_binding(mut d: Owned) -> u32 { d.n }\n\
        fn macro_use(e: Owned) { println!(\"{}\", e.n); }\n\
        fn shadowed(f: Owned) -> u32 { let f = Small(1); f.0 as u32 }\n\
        fn unused(g: Owned) {}\n\
        fn assigned(h: Owned) { let _ = h.n; h.n = 1; }\n\
        fn borrowed_mut(i: &mut Vec<u8>) { let j = &mut *i; j.push(1); }\n\
        fn shared_borrow(k: Owned) -> usize { let l = &k; l.v.len() }\n\
        pub fn exported(p: Owned) -> u32 { p.n }\n\
        fn closure(q: Owned) -> u32 { let c = || q.n; c() }";
    let probe = Probe::new(source);
    assert_eq!(pass(&probe, "v:&mutVec<u8>"), ["needless-pass:ref-mut"]);
    assert!(pass(&probe, "w:&mutVec<u8>").is_empty());
    assert_eq!(pass(&probe, "o:Owned"), ["needless-pass:by-value"]);
    assert!(pass(&probe, "c:Owned").is_empty());
    assert!(pass(&probe, "s:Small").is_empty(), "a Copy type is not worth borrowing");
    for silent in ["m:Option<u8>", "r:Result<u8,u8>", "x:Box<u8>", "b:&Owned", "mutd:Owned", "e:Owned", "f:Owned", "g:Owned", "h:Owned", "p:Owned", "q:Owned"] {
        assert!(pass(&probe, silent).is_empty(), "{silent}");
    }
    assert!(pass(&probe, "i:&mutVec<u8>").is_empty());
    assert_eq!(pass(&probe, "k:Owned"), ["needless-pass:by-value"]);
}

#[test]
fn a_parameter_that_a_move_closure_or_an_async_move_block_takes_is_not_only_read() {
    let source = "struct Owned { n: u32 }\n\
        fn closure(a: Owned) -> u32 { let c = move || a.n; c() }\n\
        fn block(b: Owned) { let f = async move { b.n }; drop(f); }\n\
        fn inner(c: Owned) { let f = move || { let g = || c.n; g() }; drop(f); }\n\
        fn around(d: Owned) { let f = || { let g = move || d.n; g() }; f(); }";
    let probe = Probe::new(source);
    for taken in ["a:Owned", "b:Owned", "c:Owned", "d:Owned"] {
        assert!(pass(&probe, taken).is_empty(), "{taken}");
    }
}

#[test]
fn a_function_whose_result_may_hold_its_borrows_is_reported_only_when_every_call_awaits_it() {
    let source = "struct Owned { n: u32 } struct S;\n\
        macro_rules! run { ($e:expr) => { drop($e) }; }\n\
        async fn awaited(a: Owned) -> u32 { a.n }\n\
        async fn held(b: Owned) -> u32 { b.n }\n\
        async fn expanded(c: Owned) -> u32 { c.n }\n\
        async fn uncalled(d: Owned) -> u32 { d.n }\n\
        impl S { async fn waited(&self, e: Owned) -> u32 { e.n } async fn kept(&self, f: Owned) -> u32 { f.n } }\n\
        fn opaque(g: Owned) -> impl Sized { g.n }\n\
        async fn go() { awaited(Owned { n: 1 }).await; held(Owned { n: 1 }).await; let x = held(Owned { n: 2 }); x.await; run!(expanded(Owned { n: 1 })); S.waited(Owned { n: 1 }).await; let y = S.kept(Owned { n: 1 }); y.await; opaque(Owned { n: 1 }); }";
    let probe = Probe::new(source);
    for reported in ["a:Owned", "d:Owned", "e:Owned"] {
        assert_eq!(pass(&probe, reported), ["needless-pass:by-value"], "{reported}");
    }
    for silent in ["b:Owned", "c:Owned", "f:Owned", "g:Owned"] {
        assert!(pass(&probe, silent).is_empty(), "{silent}");
    }
}

#[test]
fn a_function_of_a_trait_or_with_a_pointer_taken_keeps_its_parameters() {
    let source = "struct Owned { n: u32 } struct S; trait T { fn m(&self, o: Owned) -> u32; }\n\
        impl T for S { fn m(&self, o: Owned) -> u32 { o.n } }\n\
        impl S { fn own(&self, o2: Owned) -> u32 { o2.n } }\n\
        fn read(r: Owned) -> u32 { r.n }\n\
        fn used(s: S, o: Owned) -> u32 { s.own(Owned { n: 1 }); let p = read; p(o) }";
    let probe = Probe::new(source);
    assert!(pass(&probe, "o:Owned").is_empty());
    assert_eq!(pass(&probe, "o2:Owned"), ["needless-pass:by-value"]);
    assert!(pass(&probe, "r:Owned").is_empty(), "a function pointer fixes the signature");
}

#[test]
fn the_facts_of_a_place_hold_nothing_for_text_that_is_not_in_the_file() {
    assert!(Probe::new("fn f() {}").facts("missing").is_empty());
}

#[test]
fn the_types_passed_by_value_on_purpose_are_left_alone() {
    let source = "use std::borrow::Cow; use std::pin::Pin; use std::rc::Rc; use std::sync::Arc;\n\
        fn option(o: Option<Vec<u8>>) -> bool { o.is_some() }\n\
        fn result(r: Result<Vec<u8>, u8>) -> bool { r.is_ok() }\n\
        fn cow(c: Cow<'static, [u8]>) -> usize { c.len() }\n\
        fn rc(r: Rc<Vec<u8>>) -> usize { r.len() }\n\
        fn arc(a: Arc<Vec<u8>>) -> usize { a.len() }\n\
        fn boxed(b: Box<Vec<u8>>) -> usize { b.len() }\n\
        fn pinned(p: Pin<Box<Vec<u8>>>) -> usize { p.len() }\n\
        fn string(s: String) -> usize { s.len() }\n\
        fn vector(v: Vec<u8>) -> usize { v.len() }\n\
        fn tuple(t: (String, u8)) -> usize { t.0.len() }\n\
        fn generic<T: Clone>(g: T) -> T { g.clone() }\n\
        fn dynamic(imp: impl AsRef<[u8]>) -> usize { imp.as_ref().len() }";
    let probe = Probe::new(source);
    for silent in ["o:Option<Vec<u8>>", "r:Result<Vec<u8>,u8>", "c:Cow<'static,[u8]>", "r:Rc<Vec<u8>>", "a:Arc<Vec<u8>>", "b:Box<Vec<u8>>", "p:Pin<Box<Vec<u8>>>", "t:(String,u8)", "g:T", "imp:implAsRef<[u8]>"] {
        assert!(pass(&probe, silent).is_empty(), "{silent}");
    }
    assert_eq!(pass(&probe, "s:String"), ["needless-pass:by-value"]);
    assert_eq!(pass(&probe, "v:Vec<u8>"), ["needless-pass:by-value"]);
}

#[test]
fn a_parameter_is_read_only_when_every_use_of_it_reads() {
    let source = "struct Owned { n: u32, v: Vec<u8> } struct Cell2 { v: Vec<u8> }\n\
        fn field(o1: Owned) -> u32 { o1.n + 1 }\n\
        fn moved(o2: Owned) -> Vec<u8> { let kept = o2.v; kept }\n\
        fn indexed(o3: Owned) -> u8 { o3.v[0] }\n\
        fn borrowed_shared(o4: Owned) -> usize { (&o4.v).len() }\n\
        fn borrowed_mut(o5: &mut Owned) { let r = &mut o5.v; r.push(1); }\n\
        fn compound(o6: &mut Owned) -> u32 { o6.n += 1; o6.n }\n\
        fn assigned(o7: &mut Owned) { o7.n = 3; }\n\
        fn consumed(o8: Owned) -> usize { o8.v.into_iter().count() }\n\
        fn passed(o9: Owned) -> usize { size(o9) }\n\
        fn size(o: Owned) -> usize { o.v.len() }\n\
        fn parenthesised(o10: Owned) -> u32 { (o10).n }\n\
        fn dereferenced(o11: &mut Owned) -> u32 { (*o11).n }\n\
        fn macro_read(o12: Owned) -> u32 { let t = [o12.n]; t[0] }\n\
        fn read_twice(o13: Owned) -> u32 { o13.n + o13.v.len() as u32 }\n\
        fn read_and_move(o14: Owned) -> Vec<u8> { let a = o14.n; o14.v }";
    let probe = Probe::new(source);
    let by_value = vec!["needless-pass:by-value".to_owned()];
    let ref_mut = vec!["needless-pass:ref-mut".to_owned()];
    assert_eq!(pass(&probe, "o1:Owned"), by_value);
    assert!(pass(&probe, "o2:Owned").is_empty(), "a field is moved out");
    assert_eq!(pass(&probe, "o3:Owned"), by_value);
    assert_eq!(pass(&probe, "o4:Owned"), by_value);
    assert!(pass(&probe, "o5:&mutOwned").is_empty(), "a mutable borrow");
    assert!(pass(&probe, "o6:&mutOwned").is_empty(), "a compound assignment");
    assert!(pass(&probe, "o7:&mutOwned").is_empty(), "an assignment");
    assert!(pass(&probe, "o8:Owned").is_empty(), "a method that consumes a field");
    assert!(pass(&probe, "o9:Owned").is_empty(), "passed on by value");
    assert_eq!(pass(&probe, "o10:Owned"), by_value);
    assert_eq!(pass(&probe, "o11:&mutOwned"), ref_mut);
    assert_eq!(pass(&probe, "o13:Owned"), by_value);
    assert!(pass(&probe, "o14:Owned").is_empty());
}

#[test]
fn a_parameter_pattern_that_binds_more_than_a_name_is_left_alone() {
    let source = "struct Owned { n: u32 }\n\
        fn mutable(mut m1: Owned) -> u32 { m1.n }\n\
        fn by_ref(ref r1: Owned) -> u32 { r1.n }\n\
        fn plain(p1: Owned) -> u32 { p1.n }\n\
        fn shadow(s1: Owned) -> u32 { let s1 = 3; s1 }\n\
        fn nested(n1: Owned) -> u32 { fn inner(n1: Owned) -> u32 { n1.n } inner(n1) }\n\
        fn mutating(m2: &mut Vec<u8>) -> usize { m2.len() }\n\
        fn shared(m3: &Owned) -> u32 { m3.n }\n\
        fn bodiless() {}\n\
        trait T { fn declared(&self, t1: Owned); fn provided(&self, t2: Owned) -> u32 { t2.n } }\n\
        pub fn exposed(e1: Owned) -> u32 { e1.n }";
    let probe = Probe::new(source);
    assert!(pass(&probe, "mutm1:Owned").is_empty());
    assert!(pass(&probe, "refr1:Owned").is_empty());
    assert_eq!(pass(&probe, "p1:Owned"), ["needless-pass:by-value"]);
    assert!(pass(&probe, "s1:Owned").is_empty(), "a name bound twice");
    assert_eq!(pass(&probe, "m2:&mutVec<u8>"), ["needless-pass:ref-mut"]);
    assert!(pass(&probe, "m3:&Owned").is_empty());
    assert!(pass(&probe, "t1:Owned").is_empty());
    assert!(pass(&probe, "t2:Owned").is_empty(), "a method that a trait declares");
    assert!(pass(&probe, "e1:Owned").is_empty(), "public in a library");
}

#[test]
fn a_function_named_where_a_pointer_is_taken_in_its_own_file_keeps_its_parameters() {
    let source = "struct Owned { n: u32 }\n\
        fn read(r1: Owned) -> u32 { r1.n }\n\
        fn read2(r2: Owned) -> u32 { r2.n }\n\
        fn go(o: Owned) -> u32 { let p = read; p(o) }\n\
        fn go2(o: Owned) -> u32 { read2(o) }\n\
        fn read3(r3: &mut Owned) -> u32 { r3.n }\n\
        struct S; impl S { fn by_method(&self, r4: Owned) -> u32 { r4.n } }\n\
        fn go3(s: S, o: Owned) -> u32 { s.by_method(o) }";
    let probe = Probe::new(source);
    assert!(pass(&probe, "r1:Owned").is_empty());
    assert_eq!(pass(&probe, "r2:Owned"), ["needless-pass:by-value"]);
    assert_eq!(pass(&probe, "r3:&mutOwned"), ["needless-pass:ref-mut"]);
    assert_eq!(pass(&probe, "r4:Owned"), ["needless-pass:by-value"]);
}

#[test]
fn a_to_owned_or_cast_of_a_method_of_the_project_is_not_the_one_of_the_library() {
    let source = "trait Mine { fn to_owned(self) -> Self; } impl Mine for (String, u8) { fn to_owned(self) -> Self { self } }\n\
        trait Wide { fn cast(self) -> *const u32; } impl Wide for *const u8 { fn cast(self) -> *const u32 { self as *const u32 } }\n\
        fn f(t: (String, u8), p: *const u8) { t.to_owned(); p.cast(); }";
    let probe = Probe::new(source);
    assert!(!probe.has("t.to_owned()", "implicit-clone:aggregate"));
    assert!(probe.notes_with("p.cast()", "ptr_cast_align").is_empty());
}

#[test]
fn a_transmute_of_a_library_type_with_no_promised_layout_is_marked_and_of_a_type_named_alike_is_not() {
    let source = "use std::mem::transmute;\n\
        mod mine { pub struct Box { pub n: u32 } }\n\
        fn f(v: Vec<u8>, b: mine::Box, bx: Box<u32>, o: Option<u32>, c: std::marker::PhantomData<u8>) {\n\
        unsafe { let _: [usize; 3] = transmute(v); let _: u32 = transmute(b); let _: u32 = transmute(bx); let _: u32 = transmute(o); let _: () = transmute(c); } }";
    let probe = Probe::new(source);
    let marked = |wanted: &str| probe.has(wanted, "transmute:undefined-repr");
    assert!(marked("transmute(v)"), "a vector has no defined layout");
    assert!(marked("transmute(b)"), "a struct of the project named like a library type");
    assert!(!marked("transmute(bx)"));
    assert!(!marked("transmute(o)"));
    assert!(!marked("transmute(c)"));
}

#[test]
fn a_shadowed_name_in_a_format_string_is_the_local_in_sight() {
    let source = "use std::path::PathBuf;\n\
        fn f(p: PathBuf) { let p = 1; println!(\"{p}\"); }\n\
        fn g(q: PathBuf) { println!(\"{q}\"); }\n\
        fn h(r: PathBuf) { let r = PathBuf::new(); println!(\"{r}\"); }";
    let probe = Probe::new(source);
    assert!(probe.notes_with("println!(\"{p}\");", "captured-path:").is_empty());
    assert!(!probe.notes_with("println!(\"{q}\");", "captured-path:").is_empty());
    assert!(!probe.notes_with("println!(\"{r}\");", "captured-path:").is_empty(), "the local in sight is the path");
}

#[test]
fn a_parameter_a_format_string_captures_is_not_only_read() {
    let source = "struct Owned { n: u32 }\n\
        fn captured(c1: Owned) -> u32 { println!(\"{c1:?}\"); c1.n }\n\
        fn plain(c2: Owned) -> u32 { c2.n }";
    let probe = Probe::new(source);
    assert!(pass(&probe, "c1:Owned").is_empty());
    assert_eq!(pass(&probe, "c2:Owned"), ["needless-pass:by-value"]);
}

#[test]
fn a_conversion_from_a_value_the_analyzer_cannot_type_is_not_marked() {
    let source = "fn g() { let _ = u64::try_from(frob()); let _: Result<u64, _> = frob().try_into(); }";
    let probe = Probe::new(source);
    assert!(!probe.has("u64::try_from(frob())", "infallible-conversion"));
    assert!(!probe.has("frob().try_into()", "infallible-conversion"));
}
