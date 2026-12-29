use super::*;
use super::super::layout::packages;
use std::collections::BTreeMap;

/// The kind, name and root file of every target of the manifests among `files`.
fn targets(manifests: &[(&str, &str)], files: &[&str]) -> Vec<(Kind, String, String)> {
    let manifests: BTreeMap<String, String> = manifests.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect();
    of(&packages(&manifests), &files.iter().copied().collect()).into_iter().map(|target| (target.kind, target.name, target.file)).collect()
}

fn one(manifest: &str, files: &[&str]) -> Vec<(Kind, String)> {
    targets(&[("Cargo.toml", manifest)], files).into_iter().map(|(kind, _, file)| (kind, file)).collect()
}

fn row(kind: Kind, file: &str) -> (Kind, String) {
    (kind, file.to_owned())
}

const PLAIN: &str = "[package]\nname = \"a-b\"\nedition = \"2021\"\n";

const EVERY: [&str; 12] = [
    "src/lib.rs", "src/main.rs", "src/bin/one.rs", "src/bin/two/main.rs", "src/bin/two/other.rs", "tests/t.rs",
    "tests/u/main.rs", "tests/common/mod.rs", "benches/b.rs", "benches/c/main.rs", "examples/e.rs", "examples/f/main.rs",
];

#[test]
fn every_target_cargo_finds_is_listed_libraries_first_then_by_path() {
    let found = one(PLAIN, &EVERY);
    assert_eq!(found[0], row(Kind::Lib, "src/lib.rs"));
    let expected = [
        row(Kind::Bench, "benches/b.rs"), row(Kind::Bench, "benches/c/main.rs"), row(Kind::Example, "examples/e.rs"), row(Kind::Example, "examples/f/main.rs"),
        row(Kind::Bin, "src/bin/one.rs"), row(Kind::Bin, "src/bin/two/main.rs"), row(Kind::Bin, "src/main.rs"), row(Kind::Test, "tests/t.rs"), row(Kind::Test, "tests/u/main.rs"),
    ];
    assert_eq!(found[1..], expected);
    let names: Vec<String> = targets(&[("Cargo.toml", PLAIN)], &["src/lib.rs", "src/main.rs", "src/bin/a-c.rs"]).into_iter().map(|(_, name, _)| name).collect();
    assert_eq!(names, ["a_b", "a_c", "a_b"]);
}

#[test]
fn a_kind_turned_off_finds_nothing_of_it() {
    let manifest = format!("{PLAIN}autolib = false\nautobins = false\nautotests = false\nautobenches = false\nautoexamples = false\n");
    assert_eq!(one(&manifest, &EVERY), []);
}

#[test]
fn declared_targets_are_read_from_their_path_or_their_default_place() {
    let manifest = format!("{PLAIN}autotests = false\n[lib]\npath = \"code/lib.rs\"\nname = \"other-name\"\n[[bin]]\nname = \"tool\"\npath = \"tools/tool.rs\"\n[[test]]\nname = \"u\"\n[[example]]\nname = \"g\"\npath = \"demo\\\\g.rs\"\n");
    let files = ["code/lib.rs", "src/lib.rs", "tools/tool.rs", "tests/u/main.rs", "tests/t.rs", "demo/g.rs"];
    let expected = [(Kind::Lib, "other_name", "code/lib.rs"), (Kind::Example, "g", "demo/g.rs"), (Kind::Test, "u", "tests/u/main.rs"), (Kind::Bin, "tool", "tools/tool.rs")];
    assert_eq!(targets(&[("Cargo.toml", &manifest)], &files), expected.map(|(kind, name, file)| (kind, name.to_owned(), file.to_owned())));
}

#[test]
fn a_declared_name_replaces_the_found_target_of_that_name() {
    let manifest = format!("{PLAIN}[[bin]]\nname = \"a-b\"\npath = \"src/start.rs\"\n");
    assert_eq!(one(&manifest, &["src/main.rs", "src/start.rs"]), [row(Kind::Bin, "src/start.rs")]);
}

#[test]
fn a_path_that_leaves_the_project_is_ignored() {
    let manifest = format!("{PLAIN}[[test]]\nname = \"t\"\npath = \"../outside/t.rs\"\n[[bin]]\nname = \"x\"\npath = \"/src/x.rs\"\n");
    assert_eq!(one(&manifest, &["outside/t.rs", "src/x.rs"]), []);
}

#[test]
fn a_file_that_is_the_root_of_two_targets_is_one_crate() {
    let manifest = format!("{PLAIN}[[bin]]\nname = \"x\"\npath = \"src/lib.rs\"\n[[example]]\nname = \"y\"\npath = \"src/main.rs\"\n");
    assert_eq!(one(&manifest, &["src/lib.rs", "src/main.rs"]), [row(Kind::Lib, "src/lib.rs"), row(Kind::Bin, "src/main.rs")]);
}

#[test]
fn in_the_2015_edition_a_declared_target_turns_finding_its_kind_off() {
    let declared = "[[test]]\nname = \"u\"\n";
    let files = ["tests/t.rs", "tests/u.rs", "src/main.rs"];
    for package in ["[package]\nname = \"a\"\n", "[package]\nname = \"a\"\nedition = \"2015\"\n"] {
        assert_eq!(one(&format!("{package}{declared}"), &files), [row(Kind::Bin, "src/main.rs"), row(Kind::Test, "tests/u.rs")], "{package}");
    }
    assert_eq!(one(&format!("{PLAIN}{declared}"), &files).len(), 3);
    assert_eq!(one(&format!("[package]\nname = \"a\"\nautotests = true\n{declared}"), &files).len(), 3);
}

#[test]
fn the_targets_of_a_member_are_below_its_folder_and_loose_files_are_one_package() {
    let member = [("crates/a/Cargo.toml", PLAIN)];
    assert_eq!(targets(&member, &["crates/a/tests/t.rs", "tests/t.rs"]).len(), 1);
    assert_eq!(targets(&[], &["src/lib.rs", "tests/t.rs"]).len(), 2);
}
