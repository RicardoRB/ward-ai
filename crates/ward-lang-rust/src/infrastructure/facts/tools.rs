//! The attributes of a project that the analyzer can only leave unresolved, registered as tools of
//! its crates. No build script runs and no procedural macro is loaded, so the attributes of the
//! libraries and of the macro crates never resolve, and the name resolution of a crate takes such
//! attributes one at a time, each after another round over everything it could not resolve: a
//! crate with two thousand of them takes seconds. The attribute of a tool is passed over where it
//! stands, which leaves its item as that round would have left it.
use ra_ap_ide_db::{
    RootDatabase,
    base_db::{Crate, SourceDatabase as _, all_crates, salsa::{Durability, Setter as _}},
};
use ra_ap_syntax::{Edition, SyntaxKind};
use std::collections::BTreeSet;

/// Registers with each crate of the project the attributes of `units` (path, text) that no macro
/// of the project or of the standard library can answer to. It is called before the first
/// question of `db`, so no answer is worked out again.
pub(super) fn register(db: &mut RootDatabase, units: &[(&str, &str)]) {
    let crates = all_crates(db);
    let attributes = tool_attributes(db, &crates, units);
    for krate in crates.iter() {
        let mut data = krate.data(db).clone();
        if data.origin.is_local() {
            data.crate_attrs = data.crate_attrs.iter().chain(&attributes).cloned().collect();
            krate.set_data(db).with_durability(Durability::MEDIUM).to(data);
        }
    }
}

/// The crate attributes that register the names.
fn tool_attributes(db: &RootDatabase, crates: &[Crate], units: &[(&str, &str)]) -> Vec<Box<str>> {
    let started = std::time::Instant::now();
    let texts: Vec<&str> = units.iter().map(|(_, text)| *text).collect();
    let proc_macros = crates.iter().any(|krate| krate.data(db).target_kind.is_proc_macro());
    let names = unresolvable(&texts, &library_texts(db, crates), proc_macros);
    log::debug!("event=rust_facts_tools count={} elapsed_ms={}", names.len(), started.elapsed().as_millis());
    names.iter().map(|name| format!("#![register_tool({name})]").into()).collect()
}

/// The texts of the standard library as `db` holds them.
fn library_texts<'db>(db: &'db RootDatabase, crates: &[Crate]) -> Vec<&'db str> {
    let lang = crates.iter().map(|krate| krate.data(db)).filter(|data| data.origin.is_lang());
    let roots: BTreeSet<_> = lang.map(|data| db.file_source_root(data.root_file_id).source_root_id(db)).collect();
    let files = roots.into_iter().flat_map(|root| db.source_root(root).source_root(db).iter().collect::<Vec<_>>());
    files.map(|file| &**db.file_text(file).text(db)).collect()
}

/// The first segments of the attributes written in `texts` that nothing declared in `texts` or in
/// `library` can answer to. With `proc_macros`, a crate of the project is a macro crate to the
/// analyzer, so the attributes it declares resolve.
fn unresolvable<'a>(texts: &[&'a str], library: &[&str], proc_macros: bool) -> BTreeSet<&'a str> {
    let mut declared: BTreeSet<&str> = texts.iter().chain(library).flat_map(|text| declared_macros(text)).collect();
    // A built-in attribute that a `use` renames answers to its new name.
    declared.extend(texts.iter().flat_map(|text| following(text, "as")));
    if proc_macros || texts.iter().any(|text| text.contains("crate_type")) {
        declared.extend(texts.iter().flat_map(|text| proc_macro_attributes(text)));
    }
    let paths: Vec<(&str, &str)> = texts.iter().flat_map(|text| attribute_paths(text)).collect();
    let resolving: BTreeSet<&str> = paths.iter().filter(|(_, last)| declared.contains(last)).map(|(first, _)| *first).collect();
    let firsts = paths.iter().map(|(first, _)| *first);
    firsts.filter(|name| !declared.contains(name) && !resolving.contains(name) && SyntaxKind::from_keyword(name, Edition::CURRENT).is_none()).collect()
}

/// The names of the macros that `text` declares.
fn declared_macros(text: &str) -> impl Iterator<Item = &str> {
    following(text, "macro_rules").chain(following(text, "macro"))
}

/// The identifier after each `keyword` of `text`, past the `!` of `macro_rules!`.
fn following<'a>(text: &'a str, keyword: &'a str) -> impl Iterator<Item = &'a str> {
    text.match_indices(keyword).filter_map(move |(at, _)| {
        let rest = &text[at + keyword.len()..];
        let word = !text[..at].ends_with(in_identifier) && !rest.starts_with(in_identifier);
        word.then(|| identifier(rest.trim_start().trim_start_matches('!').trim_start())).filter(|name| !name.is_empty())
    })
}

/// The names of the functions that `text` marks as attribute macros.
fn proc_macro_attributes(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("proc_macro_attribute").filter_map(|(at, _)| following(&text[at..], "fn").next())
}

/// The first and the last segment of the path of each attribute written in `text`.
fn attribute_paths(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.match_indices('#').filter_map(|(at, _)| {
        let inside = text[at + 1..].strip_prefix('!').unwrap_or(&text[at + 1..]).strip_prefix('[')?.trim_start();
        let first = identifier(inside);
        let mut rest = &inside[first.len()..];
        let mut last = first;
        while let Some(next) = rest.trim_start().strip_prefix("::") {
            last = identifier(next.trim_start());
            rest = &next.trim_start()[last.len()..];
        }
        // `r#name` is a name that starts past its `#`.
        let named = first.starts_with(|c: char| c.is_alphabetic() || c == '_') && first != "_" && !inside[first.len()..].starts_with('#');
        named.then_some((first, last))
    })
}

fn identifier(text: &str) -> &str {
    &text[..text.len() - text.trim_start_matches(in_identifier).len()]
}

fn in_identifier(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(texts: &[&'static str], library: &[&str], proc_macros: bool) -> Vec<&'static str> {
        unresolvable(texts, library, proc_macros).into_iter().collect()
    }

    #[test]
    fn the_attributes_that_nothing_declares_are_registered_by_their_first_segment() {
        let text = "#![allow_it]\n#[salsa::tracked]\nfn a() {}\n#[ serde (rename)]\nstruct B;\n#[r#raw] #[$meta] #[type]\n";
        assert_eq!(names(&[text], &[], false), ["allow_it", "salsa", "serde"]);
    }

    #[test]
    fn a_name_that_a_macro_answers_to_is_left_to_the_analyzer() {
        let library = ["pub macro test($item:item) {}", "macro_rules! vec { () => {} }"];
        let text = "#[test] #[vec] #[own] #[tools::test] #[tools::other] #[check]\nmacro_rules! own { () => {} }\nuse core::prelude::v1::test as check;\n";
        assert!(names(&[text], &library, false).is_empty());
    }

    #[test]
    fn the_attributes_of_a_macro_crate_are_left_only_when_the_analyzer_knows_it_as_one() {
        let macros = "#[proc_macro_attribute]\npub fn traced(a: TokenStream, b: TokenStream) -> TokenStream { b }\n";
        let user = "#[traced]\nfn a() {}\n";
        assert_eq!(names(&[macros, user], &[], false), ["proc_macro_attribute", "traced"]);
        assert_eq!(names(&[macros, user], &[], true), ["proc_macro_attribute"]);
        assert_eq!(names(&["#![crate_type = \"proc-macro\"]\n", macros, user], &[], false), ["crate_type", "proc_macro_attribute"]);
    }
}
