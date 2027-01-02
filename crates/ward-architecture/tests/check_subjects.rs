//! Where the Java and Kotlin checks live. A check is in the folder of its subject; the only
//! modules beside those folders are the ones several subjects share, and no module has a name
//! that says nothing about what it holds. A new shared module is a row of [`SHARED`].
use std::fs;
use std::path::{Path, PathBuf};

/// The modules of `domain/checks` that several subjects share.
const SHARED: [&str; 27] = [
    "asserted_false",
    "bindings",
    "builtin_sources",
    "call_readers",
    "declaration_sites",
    "declared_types",
    "dominance",
    "field_accesses",
    "file_types",
    "finder_checks",
    "handed_over",
    "jnodes",
    "jsyntax",
    "library_names",
    "members",
    "node_readers",
    "resolved_targets",
    "scope",
    "shadowing",
    "style_nodes",
    "supertypes",
    "symbol_facts",
    "type_compat",
    "unit_graphs",
    "unit_pattern",
    "written_names",
    // The module declarations of the folder.
    "mod",
];

/// Words that name no subject and no job.
const NAMELESS: [&str; 17] = [
    "common", "extra", "helper", "helpers", "leftovers", "misc", "more", "other", "others", "quick", "simple",
    "singles", "small", "stuff", "support", "util", "utils",
];

/// Whether one of the words of a module name says nothing, as in `more2` or `typed_misc`.
fn says_nothing(module: &str) -> bool {
    module
        .split('_')
        .any(|word| NAMELESS.contains(&word.trim_end_matches(|c: char| c.is_ascii_digit())))
}

/// Folder names that cargo, the coverage gate and Ward's own Rust rules read as code that is not
/// production code: a check in one would drop out of the gate and of rules without anyone noticing.
/// A `tests.rs` module under `#[cfg(test)]` is a file, not a folder, and is fine.
const NOT_PRODUCTION: [&str; 3] = ["benches", "examples", "tests"];

/// The folders, at any depth, whose name marks their code as not production code.
fn not_production(folders: &[PathBuf]) -> Vec<String> {
    folders
        .iter()
        .filter(|path| path.extension().is_none() && NOT_PRODUCTION.contains(&stem(path)))
        .map(|path| format!("{}: its code would not count as production code", path.display()))
        .collect()
}

fn stem(path: &Path) -> &str {
    path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("")
}

/// The files and folders below `folder`, relative to it.
fn below(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).expect("a source folder") {
        let path = entry.expect("a source entry").path();
        let name = PathBuf::from(path.file_name().expect("a name"));
        if path.is_dir() {
            found.extend(below(&path).into_iter().map(|inner| name.join(inner)));
        }
        found.push(name);
    }
    found
}

/// The flat modules of `domain/checks` that are not shared ones.
fn misplaced(paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .filter(|path| path.components().count() == 1 && path.extension().is_some_and(|e| e == "rs"))
        .filter(|path| !SHARED.contains(&stem(path)))
        .map(|path| format!("{}: put it in the folder of its subject", path.display()))
        .collect()
}

/// The modules, at any depth, whose name says nothing.
fn nameless(paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .filter(|path| says_nothing(stem(path)))
        .map(|path| format!("{}: name it after what it holds", path.display()))
        .collect()
}

fn checks(layer: &str) -> Vec<PathBuf> {
    let jvm = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("ward-lang-jvm");
    let mut paths = below(&jvm.join("src").join(layer).join("checks"));
    paths.sort();
    paths
}

#[test]
fn every_java_and_kotlin_check_is_in_the_folder_of_its_subject() {
    let paths = checks("domain");
    assert!(paths.len() > 300, "the modules are found: {}", paths.len());
    assert_eq!(misplaced(&paths), Vec::<String>::new());
}

#[test]
fn every_module_of_the_java_and_kotlin_checks_says_what_it_holds() {
    assert_eq!(nameless(&checks("domain")), Vec::<String>::new());
    assert_eq!(nameless(&checks("application")), Vec::<String>::new());
}

#[test]
fn no_folder_of_the_java_and_kotlin_checks_passes_for_test_code() {
    assert_eq!(not_production(&checks("domain")), Vec::<String>::new());
    assert_eq!(not_production(&checks("application")), Vec::<String>::new());
}

#[test]
fn a_folder_that_passes_for_test_code_is_named_and_a_test_module_is_not() {
    let paths = ["tests", "casts/examples", "benches", "casts/tests.rs", "test_code"].map(PathBuf::from);
    assert_eq!(
        not_production(&paths),
        [
            "tests: its code would not count as production code",
            "casts/examples: its code would not count as production code",
            "benches: its code would not count as production code",
        ]
    );
}

#[test]
fn a_flat_module_and_a_nameless_one_are_named() {
    let paths = ["casts", "casts/narrowing.rs", "casts/more2.rs", "finder_checks.rs", "narrowing.rs", "typed_misc"]
        .map(PathBuf::from);
    assert_eq!(misplaced(&paths), ["narrowing.rs: put it in the folder of its subject"]);
    assert_eq!(
        nameless(&paths),
        ["casts/more2.rs: name it after what it holds", "typed_misc: name it after what it holds"]
    );
}
