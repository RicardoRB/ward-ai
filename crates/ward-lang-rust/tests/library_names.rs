//! The names that a Rust call through an `as` name must not take or lose, as `flow/paths.rs` lists them.
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// The names of the call entries without a receiver or a qualifier of every bundled taint
/// specification; a macro's name is none of a function.
fn bundled() -> BTreeSet<String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources").join("taint").join("rust");
    let mut names = BTreeSet::new();
    for entry in fs::read_dir(folder).expect("folder") {
        let spec: toml::Table = fs::read_to_string(entry.expect("entry").path()).expect("spec").parse().expect("toml");
        for item in spec.values().filter_map(toml::Value::as_array).flatten().filter_map(toml::Value::as_table) {
            let text = |key: &str| item.get(key).and_then(toml::Value::as_str);
            let name = text("name").filter(|name| !name.ends_with('!'));
            if text("kind") == Some("call") && text("receiver").is_none() && text("qualifier").is_none() {
                names.extend(name.map(str::to_owned));
            }
        }
    }
    names
}

#[test]
fn the_library_names_are_those_of_the_bundled_entries() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("domain").join("flow").join("paths.rs");
    let text = fs::read_to_string(source).expect("paths.rs");
    let list = text.split_once("const LIBRARY_NAMES").expect("the list").1.split_once("= [").expect("its start").1.split_once("];").expect("its end").0;
    let listed: BTreeSet<String> = list.split(',').map(|name| name.trim().trim_matches('"').to_owned()).filter(|name| !name.is_empty()).collect();
    assert_eq!(listed, bundled());
}
