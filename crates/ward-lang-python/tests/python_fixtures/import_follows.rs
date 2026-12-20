//! Imports that follow one another: `unused-import`, `redefined-while-unused` and `reimported`
//! when `import pkg.sub`, `import pkg` and others share a name.
use super::common::lines;

fn unused(source: &str) -> Vec<usize> {
    lines("unused-import", source)
}

fn redefined(source: &str) -> Vec<usize> {
    lines("redefined-while-unused", source)
}

fn reimported(source: &str) -> Vec<usize> {
    lines("reimported", source)
}

#[test]
fn a_submodule_import_nothing_reads_is_unused() {
    assert_eq!(unused("import os.path\n"), [1]);
}

#[test]
fn a_submodule_import_is_unused_beside_an_unrelated_import() {
    assert_eq!(unused("import os.path\nimport sys\n"), [1, 2]);
}

#[test]
fn a_plain_import_before_a_submodule_import_does_not_excuse_it() {
    assert_eq!(unused("import os\nimport os.path\n"), [2]);
}

#[test]
fn an_alias_of_the_package_does_not_excuse_the_submodule_import() {
    assert_eq!(unused("import os.path\nimport os as op\n"), [1, 2]);
}

#[test]
fn a_plain_import_twice_is_unused_twice() {
    assert_eq!(unused("import os\nimport os\n"), [1, 2]);
}

#[test]
fn a_later_plain_import_stands_for_the_submodule_import() {
    assert_eq!(unused("import os.path\nimport os\n"), [2]);
}

#[test]
fn an_import_does_not_excuse_a_function_that_replaces_it() {
    assert_eq!(redefined("import os\n\n\ndef os():\n    pass\n"), [4]);
}

#[test]
fn a_repeated_plain_import_is_a_redefinition() {
    assert_eq!(redefined("import os\nimport os\n"), [2]);
}

#[test]
fn a_plain_import_after_a_submodule_import_is_the_duplicate_not_a_redefinition() {
    assert!(redefined("import os.path\nimport os\n").is_empty());
}

#[test]
fn a_statement_with_several_names_does_not_make_the_package_bound() {
    assert!(reimported("import os.path, sys\nimport os\n").is_empty());
}

#[test]
fn a_plain_import_after_a_submodule_import_is_reimported() {
    assert_eq!(reimported("import os.path\nimport os\n"), [2]);
}
