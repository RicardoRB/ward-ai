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
    let paths: Vec<(&str, &str)> = texts.iter().flat_map(|text| attribute_paths(text)).collect();
    let segments: BTreeSet<&str> = paths.iter().flat_map(|(first, last)| [*first, *last]).collect();
    let mut declared = declared_in(&segments, texts, library);
    // A built-in attribute that a `use` renames answers to its new name.
    declared.extend(texts.iter().flat_map(|text| use_declarations(text)).flat_map(renames).filter_map(|name| segments.get(name).copied()));
    if proc_macros || texts.iter().any(|text| found(text, "#![crate_type").next().is_some()) {
        declared.extend(texts.iter().flat_map(|text| proc_macro_attributes(text)).filter_map(|name| segments.get(name).copied()));
    }
    let resolving: BTreeSet<&str> = paths.iter().filter(|(_, last)| declared.contains(last)).map(|(first, _)| *first).collect();
    let firsts = paths.iter().map(|(first, _)| *first);
    firsts.filter(|name| !declared.contains(name) && !resolving.contains(name) && SyntaxKind::from_keyword(name, Edition::CURRENT).is_none()).collect()
}

/// The `segments` that a macro of `texts` or of `library` is named by. The library is read on a
/// thread of its own, beside the project: the load waits for both.
fn declared_in<'a>(segments: &BTreeSet<&'a str>, texts: &[&str], library: &[&str]) -> BTreeSet<&'a str> {
    let among = |texts: &[&str]| -> Vec<&'a str> { texts.iter().flat_map(|text| declared_macros(text)).filter_map(|name| segments.get(name).copied()).collect() };
    std::thread::scope(|scope| {
        let beside = scope.spawn(|| among(library));
        let own = among(texts);
        let library = beside.join().unwrap_or_else(|payload| std::panic::resume_unwind(payload));
        own.into_iter().chain(library).collect()
    })
}

/// Where `needle`, which is ASCII, stands in `text`.
fn found<'a>(text: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    memchr::memmem::find_iter(text.as_bytes(), needle)
}

/// The names of the macros that `text` declares.
fn declared_macros(text: &str) -> impl Iterator<Item = &str> {
    found(text, "macro").filter(|&at| starts_a_word(text, at) && !commented(text, at)).filter_map(|at| {
        let rest = &text[at + "macro".len()..];
        let (name, rest) = named(rest.strip_prefix("_rules").unwrap_or(rest))?;
        (rest.is_empty() || rest.starts_with(['{', '(', '['])).then_some(name)
    })
}

/// The `use` declarations of `text`, each from its `use` to the end of the line of its `;`. A `use`
/// inside the one before is not taken again, so no byte of `text` is given twice.
fn use_declarations(text: &str) -> impl Iterator<Item = &str> {
    let mut read = 0;
    found(text, "use").filter_map(move |at| {
        if at < read || !opens_a_use(text, at) {
            return None;
        }
        let length: usize = statement(&text[at..]).map(|(line, _)| line.len()).sum();
        read = at + length;
        Some(&text[at..read])
    })
}

/// Whether the word at `at`, which begins with `use`, is the keyword that opens a statement: it is
/// the first of its line or follows the end of what stands before, after an optional `pub`.
fn opens_a_use(text: &str, at: usize) -> bool {
    let line = text[..at].rfind('\n').map_or(0, |end| end + 1);
    let before = text[line..at].trim();
    let before = before.strip_suffix(')').and_then(|rest| rest.rsplit_once('(')).map_or(before, |(head, _)| head);
    let before = before.strip_suffix("pub").unwrap_or(before).trim_end();
    starts_a_word(text, at) && !text[at + "use".len()..].starts_with(in_identifier) && (before.is_empty() || before.ends_with([';', '{', '}', ']'])) && !commented(text, at)
}

/// The names that a `use` declaration renames to.
fn renames(declaration: &str) -> impl Iterator<Item = &str> {
    let words = statement(declaration).flat_map(|(_, code)| code.split(|c| !in_identifier(c))).filter(|word| !word.is_empty());
    let mut renaming = false;
    words.filter(move |word| std::mem::replace(&mut renaming, *word == "as"))
}

/// Each line of the statement that `text` begins with, as written and without its comment.
fn statement(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.split_inclusive('\n').scan(false, |ended, line| {
        if *ended {
            return None;
        }
        let code = line.split("//").next().unwrap_or_default();
        *ended = code.contains(';');
        Some((line, code))
    })
}

/// The identifier that `rest` begins with, past the `!` of `macro_rules!`, and what is written
/// after it; none when `rest` goes on the word before it or holds no name.
fn named(rest: &str) -> Option<(&str, &str)> {
    if rest.starts_with(in_identifier) {
        return None;
    }
    let rest = rest.trim_start().trim_start_matches('!').trim_start();
    let name = identifier(rest);
    (!name.is_empty()).then(|| (name, rest[name.len()..].trim_start()))
}

fn starts_a_word(text: &str, at: usize) -> bool {
    !text[..at].ends_with(in_identifier)
}

/// Whether a comment starts before `at` on its line, which is where prose would pass for code.
fn commented(text: &str, at: usize) -> bool {
    let line = text[..at].rfind('\n').map_or(0, |end| end + 1);
    text[line..at].contains("//")
}

/// The names of the functions that `text` marks as attribute macros.
fn proc_macro_attributes(text: &str) -> impl Iterator<Item = &str> {
    found(text, "proc_macro_attribute").filter_map(|at| named(text[at..].split_once("fn")?.1).map(|(name, _)| name))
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
        let text = "#[test] #[vec] #[own] #[tools::test] #[tools::other] #[check] #[second]\nmacro_rules! own { () => {} }\nuse core::prelude::v1::test as check;\npub use core::prelude::v1::{\n    // one; of them\n    test as second,\n};\n";
        assert!(names(&[text], &library, false).is_empty());
    }

    #[test]
    fn prose_about_a_macro_or_a_rename_leaves_no_name_out() {
        let text = "/// Use it as tracked, the macro returns (a value).\n#[tracked] #[returns] #[value]\nfn a() {\n    let s = \"case 400 as value\"; // the macro value(..)\n    let used = user as value;\n}\n";
        assert_eq!(names(&[text], &[], false), ["returns", "tracked", "value"]);
    }

    #[test]
    fn a_rename_is_read_only_from_a_declaration_that_opens_with_use() {
        let text = "#[a] #[b] #[c] #[d] #[e] #[f]\nfn f() { use x::y as a; }\nuse x::y as\n    e;\nuse x::y\n    as f;\n    pub(crate) use x::{\n        y as b,\n    };\nlet used = 1 as c;\nreuse as d;\n";
        assert_eq!(names(&[text], &[], false), ["c", "d"]);
    }

    /// A walk that starts anew at each line of a long statement would read it once for each.
    #[test]
    fn no_line_of_a_long_table_is_read_twice() {
        let casts = "    1 as u8,\n".repeat(10_000);
        assert_eq!(use_declarations(&casts).count(), 0);
        let unended = "use a as b,\n".repeat(10_000);
        let read: Vec<&str> = use_declarations(&unended).collect();
        assert_eq!((read.len(), read.iter().map(|part| part.len()).sum::<usize>()), (1, unended.len()));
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
