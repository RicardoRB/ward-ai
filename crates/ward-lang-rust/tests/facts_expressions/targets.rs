//! Every target Cargo builds is a crate of the loaded project (#1359): binaries, tests, benches
//! and examples have facts, `#[cfg(test)]` code is read, and a file that several crates hold, or
//! that its own configuration leaves out, gets no finding it does not have.
use crate::support::Probe;
use ward_analysis_api::domain::types::Resolved;

const PACKAGE: &str = "[package]\nname = \"app\"\nedition = \"2021\"\n";

/// A file whose call only a crate that holds it can type.
const SIZED: &str = "pub fn size(v: Vec<u8>) -> usize { v.len() }\n";

/// Whether the call in the file at `at` is resolved, in the package of `manifest` with that file
/// and an empty library.
fn typed_at(manifest: &str, at: &str) -> bool {
    let files = [("src/lib.rs", ""), (at, SIZED)];
    !Probe::in_packages(&[("Cargo.toml", manifest)], &files, at).facts("v.len()").iter().all(|found| found.call.is_none())
}

fn resolved(probe: &Probe, wanted: &str, fact: &Resolved) -> bool {
    probe.facts(wanted).iter().any(|found| found.more.resolved.contains(fact))
}

#[test]
fn each_kind_of_target_that_cargo_finds_has_facts() {
    let found = ["src/main.rs", "src/bin/one.rs", "src/bin/two/main.rs", "tests/t.rs", "tests/u/main.rs", "benches/b.rs", "benches/c/main.rs", "examples/e.rs", "examples/f/main.rs"];
    for at in found {
        assert!(typed_at(PACKAGE, at), "{at}");
    }
}

#[test]
fn each_kind_of_declared_target_has_facts() {
    for table in ["bin", "test", "bench", "example"] {
        let manifest = format!("{PACKAGE}[[{table}]]\nname = \"x\"\npath = \"other/x.rs\"\n");
        assert!(typed_at(&manifest, "other/x.rs"), "{table}");
    }
    assert!(typed_at(&format!("{PACKAGE}[lib]\npath = \"other/x.rs\"\n"), "other/x.rs"));
}

#[test]
fn a_kind_that_is_not_found_and_a_path_out_of_the_project_have_no_facts() {
    let off = format!("{PACKAGE}autobins = false\nautotests = false\nautobenches = false\nautoexamples = false\n");
    for at in ["src/bin/one.rs", "tests/t.rs", "benches/b.rs", "examples/e.rs"] {
        assert!(!typed_at(&off, at), "{at}");
    }
    let outside = format!("{PACKAGE}[[test]]\nname = \"x\"\npath = \"../elsewhere/x.rs\"\n");
    assert!(!typed_at(&outside, "elsewhere/x.rs"));
}

#[test]
fn a_target_only_a_manifest_names_outside_its_package_has_facts_and_its_modules() {
    let manifests = [("app/Cargo.toml", "[package]\nname = \"app\"\nedition = \"2021\"\n[[test]]\nname = \"x\"\npath = \"../shared/x.rs\"\n")];
    let files = [("app/src/lib.rs", ""), ("shared/x.rs", "mod y;\n"), ("shared/y.rs", SIZED)];
    assert!(Probe::in_packages(&manifests, &files, "shared/y.rs").facts("v.len()").iter().any(|found| found.call.is_some()));
}

#[test]
fn a_development_dependency_is_seen_by_tests_and_not_by_the_library() {
    let manifests = [
        ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
        ("crates/app/Cargo.toml", "[package]\nname = \"app\"\nedition = \"2021\"\n[dev-dependencies]\nzz = { path = \"../zz\" }\n"),
        ("crates/zz/Cargo.toml", "[package]\nname = \"zz\"\nedition = \"2021\"\n"),
    ];
    let user = "fn size(h: zz::Held) -> usize { h.0.len() }\n";
    let files = [("crates/app/src/lib.rs", user), ("crates/app/tests/t.rs", user), ("crates/zz/src/lib.rs", "pub struct Held(pub Vec<u8>);\n")];
    let seen = |at: &str| Probe::in_packages(&manifests, &files, at).facts("h.0.len()").iter().any(|found| found.call.is_some());
    assert!(seen("crates/app/tests/t.rs"));
    assert!(!seen("crates/app/src/lib.rs"));
}

#[test]
fn the_code_of_a_test_module_has_facts() {
    let probe = Probe::new("#[cfg(test)]\nmod tests {\n    pub fn size(v: Vec<u8>) -> usize { v.len() }\n}\n");
    assert!(probe.facts("v.len()").iter().any(|found| found.call.is_some()));
}

#[test]
fn a_binary_that_is_not_named_main_is_a_binary() {
    let source = "#[derive(Clone, Copy)]\npub struct Big([u8; 40]);\npub fn take(b: Big) {}\n";
    let manifest = format!("{PACKAGE}[[bin]]\nname = \"tool\"\npath = \"src/tool.rs\"\n");
    let noted = |at: &str| !Probe::in_packages(&[("Cargo.toml", &manifest)], &[(at, source)], at).notes_with("b:Big", "by_value_size:").is_empty();
    assert!(noted("src/tool.rs"));
    assert!(!noted("src/lib.rs"));
}

/// What two test targets share: an item of each visibility that only one of them can use, one that
/// none uses, and an import.
const COMMON: &str = "use std::rc::Rc;\npub(super) fn helper(_: Rc<u8>) {}\npub(crate) fn spare() {}\npub(crate) fn idle() {}\n";

#[test]
fn an_item_that_one_of_the_crates_holding_its_file_uses_is_used() {
    let user = "mod common;\n#[test]\nfn t() { common::helper(Default::default()); common::spare(); }\n";
    let other = "mod common;\n";
    // The crate that uses the items comes first, then second.
    for (one, two) in [(user, other), (other, user)] {
        let mut files = vec![("src/lib.rs", ""), ("tests/a.rs", one), ("tests/b.rs", two), ("tests/common/mod.rs", COMMON)];
        for _ in 0..2 {
            let probe = Probe::in_packages(&[("Cargo.toml", PACKAGE)], &files, "tests/common/mod.rs");
            assert!(!resolved(&probe, "helper", &Resolved::UnusedItem), "{one}{two}");
            assert!(!resolved(&probe, "spare", &Resolved::UnusedItem), "{one}{two}");
            assert!(resolved(&probe, "idle", &Resolved::UnusedItem), "{one}{two}");
            assert!(!resolved(&probe, "std::rc::Rc", &Resolved::UnusedImport), "{one}{two}");
            files.reverse();
        }
    }
}

#[test]
fn a_function_that_another_crate_holding_its_file_takes_as_a_value_is_not_only_called() {
    let shared = "pub(crate) struct Owned { pub a: u32 }\npub(crate) fn read(o: Owned) -> u32 { o.a }\n";
    let passes = |second: &str| {
        let files = [("tests/a.rs", "mod common;\nfn a() { common::read(common::Owned { a: 1 }); }\n"), ("tests/b.rs", second), ("tests/common/mod.rs", shared)];
        !Probe::in_packages(&[("Cargo.toml", PACKAGE)], &files, "tests/common/mod.rs").notes_with("o:Owned", "needless-pass:").is_empty()
    };
    assert!(passes("mod common;\n"));
    assert!(!passes("mod common;\nfn b() { let f = common::read; }\n"));
}

#[test]
fn an_associated_function_that_another_crate_holding_its_file_takes_as_a_value_is_not_only_called() {
    let shared = "pub(crate) struct Owned { pub a: u32 }\npub(crate) struct Reader;\nimpl Reader {\n    pub(crate) fn read(o: Owned) -> u32 { o.a }\n}\n";
    let passes = |second: &str| {
        let files = [("tests/a.rs", "mod common;\nfn a() { common::Reader::read(common::Owned { a: 1 }); }\n"), ("tests/b.rs", second), ("tests/common/mod.rs", shared)];
        !Probe::in_packages(&[("Cargo.toml", PACKAGE)], &files, "tests/common/mod.rs").notes_with("o:Owned", "needless-pass:").is_empty()
    };
    assert!(passes("mod common;\n"));
    assert!(!passes("mod common;\nfn b() { let f = common::Reader::read; }\n"));
}

#[test]
fn a_test_folder_beside_the_root_of_the_library_keeps_its_modules() {
    let manifest = format!("{PACKAGE}[lib]\npath = \"lib.rs\"\n");
    let files = [("lib.rs", "#[cfg(test)]\nmod tests;\n"), ("tests/mod.rs", SIZED), ("tests/t.rs", "")];
    let probe = Probe::in_packages(&[("Cargo.toml", &manifest)], &files, "tests/mod.rs");
    assert!(probe.facts("v.len()").iter().any(|found| found.call.is_some()));
}

/// A file with an import and a function nothing uses, and a `.clone()` of a `Copy` value.
const IDLE: &str = "use std::rc::Rc;\nfn idle() { 1u8.clone(); }\n";

/// What the facts of the file at `at` say of the import, the function and the clone of `IDLE`.
fn findings(files: &[(&str, &str)], at: &str) -> [bool; 3] {
    let probe = Probe::in_packages(&[("Cargo.toml", PACKAGE)], files, at);
    [resolved(&probe, "std::rc::Rc", &Resolved::UnusedImport), resolved(&probe, "idle", &Resolved::UnusedItem), resolved(&probe, "1u8.clone()", &Resolved::CloneOnCopy)]
}

#[test]
fn a_file_that_its_own_configuration_leaves_out_has_no_findings() {
    let offs = ["#![cfg(feature = \"full\")]\n", "#![cfg_attr(test, cfg(feature = \"full\"))]\n", "#![cfg(not(test))]\n"];
    for off in offs {
        let left_out = format!("{off}{IDLE}");
        assert_eq!(findings(&[("tests/t.rs", &left_out)], "tests/t.rs"), [false; 3], "root {off}");
        assert_eq!(findings(&[("tests/t.rs", "mod helpers;\n"), ("tests/helpers/mod.rs", &left_out)], "tests/helpers/mod.rs"), [false; 3], "module {off}");
    }
    let kept = format!("#![cfg(test)]\n{IDLE}");
    assert_eq!(findings(&[("tests/t.rs", &kept)], "tests/t.rs"), [true; 3]);
    assert_eq!(findings(&[("tests/t.rs", "mod helpers;\n"), ("tests/helpers/mod.rs", &kept)], "tests/helpers/mod.rs"), [true; 3]);
}

#[test]
fn a_function_that_a_harness_the_compiler_or_a_macro_calls_is_not_unused() {
    let source = "#[bench]\nfn measured() {}\n#[test_case(1)]\nfn cased() {}\n#[global_allocator]\nstatic HEAP: u8 = 0;\n#[panic_handler]\nfn panics() {}\n\
        #[rstest]\nfn many() {}\n#[fixture]\nfn prepared() {}\n#[quickcheck]\nfn property() {}\n#[alloc_error_handler]\nfn exhausted() {}\n#[tokio::main]\nasync fn main() {}\nfn idle() {}\n";
    let probe = Probe::in_packages(&[("Cargo.toml", PACKAGE)], &[("benches/b.rs", source)], "benches/b.rs");
    for name in ["measured", "cased", "HEAP", "panics", "many", "prepared", "property", "exhausted", "main"] {
        assert!(!resolved(&probe, name, &Resolved::UnusedItem), "{name}");
    }
    assert!(resolved(&probe, "idle", &Resolved::UnusedItem));
}

#[test]
fn an_item_under_an_attribute_that_may_be_a_macro_is_not_unused() {
    let source = "#[cfg(test)]\nmod tests {\n    #[apply(opts)]\n    fn bash(#[case] x: bool) {}\n    #[serde(rename_all = \"lowercase\")]\n    struct Helped;\n\
        #[outside::wrapped]\n    fn wrapped() {}\n    #[inline]\n    fn plain() {}\n    #[rustfmt::skip]\n    #[must_use]\n    fn styled() -> u8 { 1 }\n}\n";
    let probe = Probe::new(source);
    for name in ["bash", "Helped", "wrapped"] {
        assert!(!resolved(&probe, name, &Resolved::UnusedItem), "{name}");
    }
    for name in ["plain", "styled"] {
        assert!(resolved(&probe, name, &Resolved::UnusedItem), "{name}");
    }
}

#[test]
fn a_test_file_does_not_change_what_is_said_of_a_source_file() {
    let lib = "pub(crate) struct Owned { pub a: u32 }\nfn read(o: Owned) -> u32 { o.a }\npub fn run() -> u32 { read(Owned { a: 1 }) }\nfn idle() {}\n";
    for test in ["", "fn t() { let f = read; println!(\"{}\", stringify!(idle)); }\n#[tagged(idle)]\nfn u() {}\n"] {
        let probe = Probe::in_packages(&[("Cargo.toml", PACKAGE)], &[("src/lib.rs", lib), ("tests/t.rs", test)], "src/lib.rs");
        assert!(!probe.notes_with("o:Owned", "needless-pass:").is_empty(), "{test}");
        assert!(resolved(&probe, "idle", &Resolved::UnusedItem), "{test}");
    }
}

/// Whether the facts of `source`, the library of a package, call the item or import at `wanted`
/// unused.
fn unused(source: &str, wanted: &str) -> bool {
    let probe = Probe::new(source);
    resolved(&probe, wanted, &Resolved::UnusedItem) || resolved(&probe, wanted, &Resolved::UnusedImport)
}

#[test]
fn a_use_in_test_code_is_no_use_of_code_that_is_shipped() {
    let items = "fn helper() {}\nconst LIMIT: u8 = 1;\nstruct Held;\n";
    let user = "fn t() { super::helper(); let _ = super::LIMIT; let _ = super::Held; assert_eq!(super::LIMIT, 1); }\n";
    let shapes = [
        format!("{items}#[cfg(test)]\nmod tests {{\n    #[test]\n    {user}}}\n"),
        format!("{items}#[cfg(all(test, not(target_os = \"none\")))]\nmod tests {{\n    {user}}}\n"),
        format!("{items}#[cfg_attr(test, cfg(test))]\nmod tests {{\n    {user}}}\n"),
        format!("{items}mod tests {{\n    #![cfg(test)]\n    {user}}}\n"),
        format!("{items}mod tests {{\n    #[test]\n    {user}}}\n"),
        format!("{items}mod tests {{\n    #[cfg(test)]\n    {user}}}\n"),
    ];
    for source in &shapes {
        for name in ["helper", "LIMIT", "Held"] {
            assert!(unused(source, name), "{name} {source}");
        }
    }
    let shipped = format!("{items}mod other {{\n    pub(super) {user}}}\n");
    for name in ["helper", "LIMIT", "Held"] {
        assert!(!unused(&shipped, name), "{name}");
    }
}

#[test]
fn a_test_module_in_a_file_of_its_own_is_test_code() {
    let files = [("src/lib.rs", "fn helper() {}\n#[cfg(test)]\nmod tests;\n"), ("src/tests.rs", "fn t() { super::helper(); }\nfn idle() {}\nfn used() {}\nfn u() { used() }\n")];
    let of = |at: &str, wanted: &str| resolved(&Probe::in_packages(&[("Cargo.toml", PACKAGE)], &files, at), wanted, &Resolved::UnusedItem);
    assert!(of("src/lib.rs", "helper"));
    assert!(of("src/tests.rs", "idle"));
    assert!(!of("src/tests.rs", "used"));
}

#[test]
fn an_import_that_only_test_code_needs_is_unused() {
    let tests = "#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn t() { let _: Held = Held; let _: Other = Other; }\n}\n";
    let inner = "mod a {\n    pub(crate) struct Held;\n    pub(crate) struct Other;\n}\n";
    for (import, one, two) in [("use a::Held;\nuse a::Other;\n", "a::Held", "a::Other"), ("use a::{Held, Other};\n", "Held", "Other")] {
        let source = format!("{import}{inner}{tests}");
        assert!(unused(&source, one) && unused(&source, two), "{import}");
    }
    let test_import = "mod a { pub(crate) struct Held; }\n#[cfg(test)]\nmod tests {\n    use super::a::Held;\n    fn t() { let _ = Held; }\n}\n";
    assert!(!unused(test_import, "super::a::Held"));
}

#[test]
fn an_item_of_test_code_counts_the_uses_of_tests() {
    let source = "#[cfg(test)]\nmod tests {\n    fn helper() {}\n    fn idle() {}\n    #[test]\n    fn t() { helper(); }\n}\n";
    assert!(!unused(source, "helper"));
    assert!(unused(source, "idle"));
    let target = "fn helper() {}\nfn idle() {}\n#[test]\nfn t() { helper(); }\n";
    let probe = Probe::in_packages(&[("Cargo.toml", PACKAGE)], &[("tests/t.rs", target)], "tests/t.rs");
    assert!(!resolved(&probe, "helper", &Resolved::UnusedItem));
    assert!(resolved(&probe, "idle", &Resolved::UnusedItem));
}

#[test]
fn a_use_in_code_that_only_tests_leave_out_is_a_use() {
    let inline = "use a::Held;\nmod a { pub(crate) struct Held; }\nfn run() {}\nfn idle() {}\n#[cfg(not(test))]\nfn main() { run(); let _ = Held; }\n";
    assert!(!unused(inline, "run"));
    assert!(!unused(inline, "a::Held"));
    assert!(unused(inline, "idle"));
    for declaration in ["#[cfg(not(test))]\nmod real;\n", "#[cfg(not(test))]\nmod outer { mod real; }\n#[cfg(not(test))]\nmod real;\n"] {
        let library = format!("pub(crate) fn run() {{}}\nfn idle() {{}}\n{declaration}");
        let files = [("src/lib.rs", library.as_str()), ("src/real.rs", "pub fn go() { crate::run(); }\n")];
        let probe = Probe::in_packages(&[("Cargo.toml", PACKAGE)], &files, "src/lib.rs");
        assert!(!resolved(&probe, "run", &Resolved::UnusedItem), "{declaration}");
        assert!(resolved(&probe, "idle", &Resolved::UnusedItem), "{declaration}");
    }
}

#[test]
fn a_function_that_a_test_takes_as_a_value_is_not_only_called() {
    let shared = "struct Owned { a: u32 }\nfn read(o: Owned) -> u32 { o.a }\nfn call() { read(Owned { a: 1 }); }\n#[cfg(test)]\nmod tests {\n    fn t() { let f = super::read; }\n}\n";
    assert!(Probe::new(shared).notes_with("o:Owned", "needless-pass:").is_empty());
}

#[test]
fn a_name_in_a_macro_of_another_crate_inside_one_that_expands_is_a_use() {
    let items = "const NO: &str = \"x\";\nconst IDLE: &str = \"y\";\npub fn reply(_: Vec<u8>) {}\n";
    let calls = ["reply(vec![json!(false), json!(NO)])", "assert_eq!(1, json!([false, NO]))", "let _ = format!(\"{}\", json!(NO))", "let _ = vec![vec![outside::json!(NO)]]"];
    for call in calls {
        let source = format!("{items}pub fn f() {{ {call}; }}\n");
        assert!(!unused(&source, "NO"), "{call}");
        assert!(unused(&source, "IDLE"), "{call}");
        let tested = format!("{items}#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn t() {{ {call}; }}\n}}\n");
        assert!(unused(&tested, "NO"), "{call}");
    }
}

/// Code that another platform builds, under each of the ways to say so.
const ELSEWHERE: &str = "target_os = \"none\"";

#[test]
fn code_that_the_configuration_leaves_out_has_no_facts() {
    let body = "{\n    use std::fs::File;\n    fn open(p: &str) { let _ = File::open(p); let v: u8 = 1; let _ = v.clone(); }\n    fn idle() {}\n}\n";
    let active = "mod platform {\n    use std::rc::Rc;\n    pub fn go() {}\n}\n";
    let offs = [format!("#[cfg({ELSEWHERE})]\n"), "#[cfg(not(test))]\n".to_owned(), format!("#[cfg_attr(test, cfg({ELSEWHERE}))]\n")];
    for off in offs {
        for source in [format!("{off}mod platform {body}#[cfg(not({ELSEWHERE}))]\n{active}"), format!("{off}mod other {body}{active}")] {
            let probe = Probe::new(&source);
            for wanted in ["std::fs::File", "idle", "v.clone()"] {
                assert!(probe.facts(wanted).iter().all(|found| found.more.resolved.is_empty()), "{wanted} {source}");
            }
            assert!(probe.facts("File::open(p)").iter().all(|found| found.call.is_none()), "{source}");
            assert!(resolved(&probe, "std::rc::Rc", &Resolved::UnusedImport), "{source}");
        }
    }
}

#[test]
fn a_module_file_that_the_configuration_leaves_out_has_no_facts() {
    let body = "use std::rc::Rc;\nfn idle() { let v = vec![1u8]; v.len(); }\n";
    let inner = format!("#![cfg({ELSEWHERE})]\n{body}");
    let library = format!("#[cfg({ELSEWHERE})]\nmod platform;\n#[cfg(not({ELSEWHERE}))]\n#[path = \"other.rs\"]\nmod platform;\n#[cfg(all())]\nmod inner;\n");
    let files = [("src/lib.rs", library.as_str()), ("src/platform.rs", body), ("src/other.rs", body), ("src/inner.rs", inner.as_str())];
    let of = |at: &str| {
        let probe = Probe::in_packages(&[("Cargo.toml", PACKAGE)], &files, at);
        let called = probe.facts("v.len()").iter().any(|found| found.call.is_some());
        (resolved(&probe, "std::rc::Rc", &Resolved::UnusedImport), resolved(&probe, "idle", &Resolved::UnusedItem), called)
    };
    assert_eq!(of("src/platform.rs"), (false, false, false));
    assert_eq!(of("src/inner.rs"), (false, false, false));
    assert_eq!(of("src/other.rs"), (true, true, true));
}

#[test]
fn an_import_that_starts_another_use_is_used() {
    let base = "mod base { pub mod emoji { pub mod typing { pub fn active() {} pub fn closing() {} } } }\n";
    let uses = [
        ("use base::emoji::typing;\npub use typing::{active, closing};\n", "base::emoji::typing"),
        ("use base::emoji::typing;\nuse typing::active;\npub fn f() { active(); }\n", "base::emoji::typing"),
        ("use base::emoji::typing as t;\nuse t::active;\npub fn f() { active(); }\n", "base::emoji::typing as t"),
        ("use base::emoji::{typing};\npub use self::typing::active;\n", "typing"),
        ("use base::emoji::typing;\npub use {typing::{self as t2}};\n", "base::emoji::typing"),
    ];
    for (source, import) in uses {
        assert!(!unused(&format!("{base}{source}"), import), "{source}");
    }
    let chain = format!("{base}use base::emoji::typing;\nuse typing::active;\n");
    assert!(!unused(&chain, "base::emoji::typing"));
    assert!(unused(&chain, "typing::active"));
    let idle = format!("{base}use base::emoji::typing;\nuse base::emoji::typing::active;\n");
    assert!(unused(&idle, "base::emoji::typing"));
}

#[test]
fn a_use_in_a_module_that_several_crates_hold_is_a_use_in_each_of_them() {
    let common = "use super::helper;\nuse super::Held;\npub fn go() { helper(); let _ = Held; }\n";
    let own = "mod common;\nfn helper() {}\nstruct Held;\n#[test]\nfn t() { common::go(); }\n";
    let alone = "fn helper() {}\n";
    let files = [("src/lib.rs", ""), ("tests/a.rs", own), ("tests/b.rs", own), ("tests/c.rs", alone), ("tests/common/mod.rs", common)];
    let of = |at: &str, wanted: &str| resolved(&Probe::in_packages(&[("Cargo.toml", PACKAGE)], &files, at), wanted, &Resolved::UnusedItem);
    for at in ["tests/a.rs", "tests/b.rs"] {
        assert!(!of(at, "helper") && !of(at, "Held"), "{at}");
    }
    assert!(of("tests/c.rs", "helper"));
}

#[test]
fn a_name_given_to_a_macro_of_the_project_that_calls_one_of_another_crate_is_a_use() {
    let wrap = "macro_rules! wrap { ($($t:tt)*) => { somewhere::outside! { $($t)* } } }\nmacro_rules! forward { ($f:ident) => { somewhere::outside! { fn c() { $f() } } } }\n\
        macro_rules! own { ($($i:item)*) => { $($i)* } }\nfn helper() {}\nfn idle() {}\n";
    let calls = [
        "wrap! { fn a() { helper() } }",
        "wrap! { fn b() { assert!(true); helper() } }",
        "forward!(helper);",
        "#[cfg(all())]\nwrap! { fn d() { helper() } }",
        "own! { wrap! { fn e() { helper() } } }",
        "somewhere::item! { fn f() { helper() } }",
        "fn g() { somewhere::expression!(helper()); }",
    ];
    for call in calls {
        let source = format!("{wrap}{call}\n");
        assert!(!unused(&source, "helper"), "{call}");
        assert!(unused(&source, "idle"), "{call}");
    }
}

#[test]
fn a_part_of_a_name_that_a_macro_joins_keeps_the_items_it_can_name() {
    let items = "const ROCKET_A: u8 = 0;\nconst A_TAIL: u8 = 0;\nconst MY_MID_ONE: u8 = 0;\nconst IDLE: u8 = 0;\n";
    let uses = [
        "macro_rules! routes { ($($route:ident),*) => { somewhere::paste! { fn f() { $( [<ROCKET_ $route>] )* } } } }\nfn g() { somewhere::paste! { [<a _TAIL>]; [<x _MID_ y>]; } }\n",
        "fn g() { somewhere::paste! { [<ROCKET_ a>]; [<$x:upper _TAIL>]; [<$x _MID_ $y>]; } }\n",
    ];
    for used in uses {
        let source = format!("{items}{used}");
        for name in ["ROCKET_A", "A_TAIL", "MY_MID_ONE"] {
            assert!(!unused(&source, name), "{name} {used}");
        }
        assert!(unused(&source, "IDLE"), "{used}");
    }
}

#[test]
fn a_name_that_a_format_string_of_an_attribute_captures_is_a_use() {
    let items = "const MSG: &str = \"m\";\nconst CODE: u8 = 9;\nconst IDLE: u8 = 0;\n";
    let source = format!("{items}#[derive(Error)]\n#[error(\"{{MSG}}: {{id:?}} (code {{CODE:?}})\")]\npub struct Failed {{ id: u8 }}\n#[doc = \"{{IDLE}}\"]\npub struct Documented;\n");
    assert!(!unused(&source, "MSG"));
    assert!(!unused(&source, "CODE"));
    assert!(unused(&source, "IDLE"));
}

#[test]
fn a_name_in_code_that_the_configuration_leaves_out_is_a_use() {
    let items = "use a::Held;\nmod a { pub(crate) struct Held; }\npub(crate) fn run() {}\nfn idle() {}\n";
    for off in ["feature = \"full\"", "windows", ELSEWHERE] {
        let call = "pub fn go() { crate::run(); let _ = crate::Held; }\n";
        let inline = format!("{items}#[cfg({off})]\nmod real {{\n    {call}}}\n");
        let single = format!("{items}#[cfg({off})]\n{call}");
        let apart = format!("{items}#[cfg({off})]\nmod real;\n");
        let inner = format!("#![cfg({off})]\n{call}");
        let cases = [
            vec![("src/lib.rs", inline.as_str())],
            vec![("src/lib.rs", single.as_str())],
            vec![("src/lib.rs", apart.as_str()), ("src/real.rs", call)],
            vec![("src/lib.rs", apart.as_str()), ("src/real.rs", "mod deep;\n"), ("src/real/deep.rs", call)],
            vec![("src/lib.rs", apart.as_str()), ("src/real/mod.rs", "mod deep;\n"), ("src/real/deep.rs", call)],
        ];
        for files in cases {
            let probe = Probe::in_packages(&[("Cargo.toml", PACKAGE)], &files, "src/lib.rs");
            assert!(!resolved(&probe, "run", &Resolved::UnusedItem), "{files:?}");
            assert!(!resolved(&probe, "a::Held", &Resolved::UnusedImport), "{files:?}");
            assert!(resolved(&probe, "idle", &Resolved::UnusedItem), "{files:?}");
        }
        let library = format!("{items}mod real;\n");
        let probe = Probe::in_packages(&[("Cargo.toml", PACKAGE)], &[("src/lib.rs", library.as_str()), ("src/real.rs", inner.as_str())], "src/lib.rs");
        assert!(!resolved(&probe, "run", &Resolved::UnusedItem), "inner {off}");
    }
}

#[test]
fn a_declaration_in_code_that_the_configuration_leaves_out_is_no_use() {
    let twin = "fn idle() {}\n#[cfg(windows)]\nfn idle() {}\n#[cfg(windows)]\nmod other { fn idle() { let _ = std::mem::drop::<u8>; } }\nfn drop() {}\n";
    assert!(unused(twin, "idle"));
    assert!(unused(twin, "drop"));
}
