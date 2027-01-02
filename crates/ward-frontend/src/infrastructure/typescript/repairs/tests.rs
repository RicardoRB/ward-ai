use super::*;
use ward_frontend_core::infrastructure::repair::checks::{Read, faults, outline};

fn read(flavor: Flavor, text: &str, lists: &Lists<View>) -> Read {
    let grammar = Ecma { flavor, original: text, first: Cell::new(None) };
    let repaired = repair::parse(&grammar, lists, text.to_owned()).expect("parses");
    Read {
        tree: outline(repaired.tree.root_node()),
        failed: repaired.failure.is_some(),
        applied: repaired.applied.iter().map(|applied| applied.name).collect(),
    }
}

/// The parser asks the C library what a blank is. That of Windows counts the no-break space, so the
/// example of `non-ascii-blank` is read there without the repair.
fn read_without_a_repair(language: &str) -> Vec<String> {
    let faults = ["has an example that is read without it", "is not applied to its example"];
    let faults: &[&str] = if cfg!(windows) { &faults } else { &[] };
    faults.iter().map(|fault| format!("{language} repair `non-ascii-blank` {fault}")).collect()
}

fn assert_every_repair_needs_its_example(flavor: Flavor) {
    let found = faults(flavor.name(), &flavor.lists(), |text, lists| read(flavor, text, lists));
    assert_eq!(found, read_without_a_repair(flavor.name()));
}

#[test]
fn every_repair_of_typescript_has_an_example_that_needs_it() {
    assert_every_repair_needs_its_example(Flavor::TypeScript);
}

#[test]
fn every_repair_of_tsx_has_an_example_that_needs_it() {
    assert_every_repair_needs_its_example(Flavor::Tsx);
}

#[test]
fn every_repair_of_javascript_has_an_example_that_needs_it() {
    assert_every_repair_needs_its_example(Flavor::JavaScript);
}

#[test]
fn a_method_that_looks_like_a_repaired_fragment_is_not_edited() {
    let fragment = "call (a) {\n}\n";
    let method = "class C {\n x() {}\n call (a) {\n}\n}\n";
    let text = format!("{fragment}{fragment}{fragment}{method}");
    let repaired = parse(&text, Flavor::TypeScript).expect("read");
    assert_eq!(repaired.text, format!("{}{method}", "call (a);{\n}\n".repeat(3)));
    assert_eq!(repaired.applied.len(), 3);
}
