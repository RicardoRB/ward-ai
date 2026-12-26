//! Finds the files that a `#[cfg(test)] mod x;` declaration makes test code.
use super::test_code;
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SourceUnit;

static MODULE: LazyLock<StdBuiltin> = LazyLock::new(|| {
    StdBuiltin::new(
        r"((?:(?:#\[[^\]]*\]|//[^\n]*)\s*)*)(?:pub(?:\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z_0-9]*)\s*;",
    )
});
static PATH_ATTRIBUTE: LazyLock<StdBuiltin> =
    LazyLock::new(|| StdBuiltin::new(r#"#\[path\s*=\s*"([^"]*)"\s*\]"#));
static COMMENT: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"//[^\n]*"));
static ATTRIBUTE: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r"#!?\[[^\]]*\]"));
const MODULE_ROOTS: [&str; 3] = ["lib.rs", "main.rs", "mod.rs"];

/// The paths of the files that a test-only `mod x;` declaration names, such as `#[cfg(test)] mod x;`
/// or any declaration of a file that starts with `#![cfg(test)]`, with the files that those declare
/// in turn. shortcut: the declarations are read from the text, so one inside a
/// comment or a string counts; upgrade when such a file is wrongly taken as test code.
#[must_use]
pub fn files(units: &[SourceUnit]) -> BTreeSet<String> {
    let sources: BTreeMap<String, &str> = units
        .iter()
        .map(|unit| (unit.path().replace('\\', "/"), unit.text()))
        .collect();
    let mut files = BTreeSet::new();
    let mut pending = VecDeque::new();
    for (path, source) in &sources {
        for found in declared(path, source, !starts_as_test(source)) {
            if files.insert(found.clone()) {
                pending.push_back(found);
            }
        }
    }
    while let Some(path) = pending.pop_front() {
        let source = sources.get(&path).copied().unwrap_or("");
        for found in declared(&path, source, false) {
            if files.insert(found.clone()) {
                pending.push_back(found);
            }
        }
    }
    files
}

/// Whether the file says in an inner attribute, before any item, that it is test code.
fn starts_as_test(source: &str) -> bool {
    source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .take_while(|line| line.starts_with("#!"))
        .any(test_code::is_test_attribute)
}

/// Whether one of the written attributes marks what it stands on as test code.
fn has_test_attribute(attributes: &str) -> bool {
    ATTRIBUTE.captures_iter(attributes).any(|found| test_code::is_test_attribute(&found[0]))
}

/// The files that the `mod x;` declarations of `path` name, test ones only if asked.
fn declared(path: &str, source: &str, test_only: bool) -> Vec<String> {
    let (directory, name) = path
        .rfind('/')
        .map_or(("", path), |slash| (&path[..=slash], &path[slash + 1..]));
    let base = if MODULE_ROOTS.contains(&name) {
        directory.to_owned()
    } else {
        format!("{directory}{}/", name.strip_suffix(".rs").unwrap_or(name))
    };
    let mut found = Vec::new();
    for module in MODULE.captures_iter(source) {
        // The comments between the attributes go first, so a commented-out one does not count.
        let attributes = &*COMMENT.replace_all(&module[1], "");
        if test_only && !has_test_attribute(attributes) {
            continue;
        }
        if let Some(custom) = PATH_ATTRIBUTE.captures(attributes) {
            found.push(format!("{directory}{}", &custom[1]));
        } else {
            found.push(format!("{base}{}.rs", &module[2]));
            found.push(format!("{base}{}/mod.rs", &module[2]));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::files;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};

    #[test]
    fn a_test_module_and_what_it_declares_are_test_files() {
        let lib = "#[cfg(test)]\nmod checks;\nmod real;\n#[cfg(test)]\n#[path = \"t/x.rs\"]\nmod y;";
        let units = [
            SourceUnit::new("src/lib.rs", AnalysisLanguage::Rust, lib).expect("unit"),
            SourceUnit::new("src/checks.rs", AnalysisLanguage::Rust, "pub mod deep;").expect("unit"),
        ];
        let found: Vec<String> = files(&units).into_iter().collect();
        assert_eq!(
            found,
            [
                "src/checks.rs",
                "src/checks/deep.rs",
                "src/checks/deep/mod.rs",
                "src/checks/mod.rs",
                "src/t/x.rs"
            ]
        );
    }
}
