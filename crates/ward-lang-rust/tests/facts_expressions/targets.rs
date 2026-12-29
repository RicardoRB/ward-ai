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
