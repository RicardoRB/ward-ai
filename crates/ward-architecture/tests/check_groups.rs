//! Every group of checks of a language crate is joined. A group is a module that holds a
//! `checks()` or `groups()` function, or a table of rules (`RULES`, `OWN_RULES`, `SCANS`,
//! `SCAN_GROUPS`). Its parent module, or a module next to it, must name it as `<module>::<item>`.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const TABLES: [&str; 4] = ["RULES", "OWN_RULES", "SCANS", "SCAN_GROUPS"];

/// The item of a line that declares a group, at the top level of a file.
fn group_item(line: &str) -> Option<&str> {
    // A group is visible to the module that joins it: a private function of that name is none.
    let (restricted, rest) = match line.strip_prefix("pub(super) ").or_else(|| line.strip_prefix("pub(crate) ")) {
        Some(rest) => (true, rest),
        None => (false, line.strip_prefix("pub ")?),
    };
    if let Some(constant) = rest.strip_prefix("const ") {
        let name = constant.split(':').next()?;
        return (restricted && TABLES.contains(&name)).then_some(name);
    }
    let name = rest.strip_prefix("fn ")?.split('(').next()?;
    (name == "checks" || (restricted && name == "groups")).then_some(name)
}

/// The module that `file` declares and the folder of the module that holds it.
fn module_of(file: &Path) -> Option<(String, PathBuf)> {
    let stem = file.file_stem()?.to_str()?;
    let module = if stem == "mod" { file.parent()? } else { file };
    Some((module.file_stem()?.to_str()?.to_owned(), module.parent()?.to_path_buf()))
}

fn code(text: &str) -> String {
    text.lines().filter(|line| !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

/// Whether `text` holds `name` with no letter of a longer name before it.
fn names(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(at, _)| !text[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_'))
}

/// The groups among `sources` that no module beside or above them names.
fn unjoined(sources: &BTreeMap<PathBuf, String>) -> Vec<String> {
    let mut missing = Vec::new();
    for (file, text) in sources {
        let Some((module, holder)) = module_of(file) else { continue };
        for item in text.lines().filter_map(group_item) {
            let reference = format!("{module}::{item}");
            let joined = sources.iter().any(|(other, text)| {
                let beside = other.parent() == Some(holder.as_path()) || *other == holder.with_extension("rs");
                other != file && beside && names(&code(text), &reference)
            });
            if !joined {
                missing.push(format!("{}: {reference} is not joined", file.display()));
            }
        }
    }
    missing
}

fn read_sources(dir: &Path, sources: &mut BTreeMap<PathBuf, String>) {
    for entry in fs::read_dir(dir).expect("a source folder") {
        let path = entry.expect("a source entry").path();
        if path.is_dir() {
            read_sources(&path, sources);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = fs::read_to_string(&path).expect("a source file");
            sources.insert(path, text);
        }
    }
}

#[test]
fn every_group_of_checks_of_every_language_crate_is_joined() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut sources = BTreeMap::new();
    for entry in fs::read_dir(&crates).expect("the crates") {
        let path = entry.expect("a crate").path();
        if path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("ward-lang-")) {
            read_sources(&path.join("src"), &mut sources);
        }
    }
    let groups = sources.values().flat_map(|text| text.lines().filter_map(group_item)).count();
    assert!(groups > 100, "the groups are found: {groups}");
    assert_eq!(unjoined(&sources), Vec::<String>::new());
}

#[test]
fn a_group_that_no_module_joins_is_named() {
    let source = |path: &str, text: &str| (PathBuf::from(path), text.to_owned());
    let mut sources = BTreeMap::from([
        source("checks/mod.rs", "CheckGroup::new(\"docs\", docs::checks()),\n// names::checks()\nold_names::checks()"),
        source("checks/docs.rs", "pub(super) fn checks() -> Vec<Row> {"),
        source("checks/names.rs", "pub(super) fn checks() -> Vec<Row> {"),
        source("checks/kotlin/mod.rs", "pub(crate) fn groups() -> Vec<CheckGroup> {"),
        source("checks/table/mod.rs", "pub(super) const RULES: &[Row] = &[];"),
    ]);
    assert_eq!(
        unjoined(&sources),
        [
            "checks/kotlin/mod.rs: kotlin::groups is not joined",
            "checks/names.rs: names::checks is not joined",
            "checks/table/mod.rs: table::RULES is not joined",
        ]
    );
    sources.insert(PathBuf::from("checks/mod.rs"), "docs::checks(); names::checks(); kotlin::groups(); table::RULES".to_owned());
    assert_eq!(unjoined(&sources), Vec::<String>::new());
}
