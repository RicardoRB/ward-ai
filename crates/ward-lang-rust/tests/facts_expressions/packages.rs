//! A file that a crate of another package takes in, with `#[path]` or `include!` or by holding the
//! package, has the facts of that crate, and a crate sees the types of the packages it depends on
//! (#1406).
use crate::support::Probe;

const WORKSPACE: (&str, &str) = ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
const FIRST: (&str, &str) = ("crates/aa/Cargo.toml", "[package]\nname = \"aa\"\nedition = \"2021\"\n");
const SECOND: (&str, &str) = ("crates/bb/Cargo.toml", "[package]\nname = \"bb\"\nedition = \"2021\"\n");
const DEPENDING: (&str, &str) = ("crates/bb/Cargo.toml", "[package]\nname = \"bb\"\nedition = \"2021\"\n[dependencies]\naa = { path = \"../aa\" }\n");

/// A file that only a crate which takes it in can type.
const SHARED: &str = "pub fn size(v: Vec<u8>) -> usize { v.len() }\n";

/// Whether the call in the file at `at` of the project is resolved, which needs a crate that holds
/// the file.
fn typed(manifests: &[(&str, &str)], files: &[(&str, &str)], at: &str) -> bool {
    Probe::in_packages(manifests, files, at).facts("v.len()").into_iter().any(|found| found.call.is_some())
}

/// `crates/bb/src/shared.rs`, which no `mod` of `bb` declares, taken into `aa` as `takes` says.
fn taken_by_the_first(takes: &str) -> bool {
    let files = [("crates/aa/src/lib.rs", takes), ("crates/bb/src/lib.rs", ""), ("crates/bb/src/shared.rs", SHARED)];
    typed(&[WORKSPACE, FIRST, SECOND], &files, "crates/bb/src/shared.rs")
}

#[test]
fn a_file_no_crate_takes_in_has_no_facts() {
    assert!(!taken_by_the_first(""));
}

#[test]
fn a_file_of_another_package_taken_in_by_path_has_facts() {
    assert!(taken_by_the_first("#[path = \"../../bb/src/shared.rs\"]\nmod shared;\n"));
    assert!(taken_by_the_first("#[cfg_attr(any(unix, windows), path = \"../../bb/src/shared.rs\")]\nmod shared;\n"));
    assert!(taken_by_the_first("#[path = \"../../bb/src\"]\nmod inner { mod shared; }\n"));
    assert!(taken_by_the_first("mod inner { #[path = \"../../../bb/src/shared.rs\"] mod shared; }\n"));
}

/// Whether `aa`, whose root file is `takes`, calls into what it takes in by `include!`. The analyzer
/// gives no facts for the included file itself, so the file that includes it is asked.
fn included_by_the_first(takes: &str, more: &[(&str, &str)]) -> bool {
    let lib = format!("{takes}fn z() {{ let n = size(Vec::new()); n.count_ones(); }}\n");
    let mut files = vec![("crates/aa/src/lib.rs", lib.as_str()), ("crates/bb/src/lib.rs", ""), ("crates/bb/src/shared.rs", SHARED)];
    files.extend_from_slice(more);
    let probe = Probe::in_packages(&[WORKSPACE, FIRST, SECOND], &files, "crates/aa/src/lib.rs");
    probe.facts("n.count_ones()").into_iter().any(|found| found.call.is_some())
}

#[test]
fn a_file_of_another_package_taken_in_by_include_gives_its_items() {
    assert!(!included_by_the_first("", &[]));
    assert!(included_by_the_first("include!(\"../../bb/src/shared.rs\");\n", &[]));
    assert!(included_by_the_first("include!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../bb/src/shared.rs\"));\n", &[]));
    assert!(included_by_the_first("macro_rules! take { ($p:literal) => { include!($p); }; }\ntake!(\"../../bb/src/shared.rs\");\n", &[]));
}

#[test]
fn a_file_of_another_package_reached_through_a_file_outside_every_package_gives_its_items() {
    assert!(included_by_the_first("include!(\"../../../all.rs\");\n", &[("all.rs", "include!(\"crates/bb/src/shared.rs\");\n")]));
}

#[test]
fn a_file_outside_every_package_taken_in_has_facts() {
    let files = [("crates/aa/src/lib.rs", "#[path = \"../../../shared.rs\"]\nmod shared;\n"), ("shared.rs", SHARED)];
    assert!(typed(&[WORKSPACE, FIRST], &files, "shared.rs"));
}

#[test]
fn a_file_of_a_member_taken_in_by_the_package_at_the_root_has_facts() {
    const ROOT: (&str, &str) = ("Cargo.toml", "[package]\nname = \"app\"\nedition = \"2021\"\n[workspace]\nmembers = [\"crates/*\"]\n");
    let files = [("src/lib.rs", "#[path = \"../crates/bb/src/shared.rs\"]\nmod shared;\n"), ("crates/bb/src/lib.rs", ""), ("crates/bb/src/shared.rs", SHARED)];
    assert!(typed(&[ROOT, SECOND], &files, "crates/bb/src/shared.rs"));
}

#[test]
fn a_module_that_lies_in_a_package_inside_the_source_folder_of_another_has_facts() {
    const INNER: (&str, &str) = ("crates/aa/src/inner/Cargo.toml", "[package]\nname = \"inner\"\nedition = \"2021\"\n");
    let files = [("crates/aa/src/lib.rs", "mod inner;\n"), ("crates/aa/src/inner/mod.rs", SHARED)];
    assert!(typed(&[WORKSPACE, FIRST, INNER], &files, "crates/aa/src/inner/mod.rs"));
}

#[test]
fn a_crate_sees_the_types_of_the_package_it_depends_on() {
    let files = [("crates/aa/src/lib.rs", "pub struct Held(pub Vec<u8>);\n"), ("crates/bb/src/lib.rs", "pub fn size(h: aa::Held) -> usize { let v = h.0; v.len() }\n")];
    assert!(typed(&[WORKSPACE, FIRST, DEPENDING], &files, "crates/bb/src/lib.rs"));
}
