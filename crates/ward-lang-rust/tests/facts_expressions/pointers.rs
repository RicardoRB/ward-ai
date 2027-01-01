//! A function keeps its parameters when a pointer to it is taken anywhere in the project, and a
//! function that is only called does not, however the call is written (#1406).
use crate::support::Probe;

/// Whether `needless-pass` marks the parameter `o:Owned` of the function `read` declared in
/// `src/lib.rs` after `declared`, with `other` in `src/other.rs`.
fn marked(declared: &str, other: &str) -> bool {
    let lib = format!("mod other;\npub(crate) struct Owned {{ pub(crate) n: u32 }}\n{declared}\n");
    let probe = Probe::of(&[("src/lib.rs", &lib), ("src/other.rs", other)], "src/lib.rs");
    !probe.notes_with("o:Owned", "needless-pass:").is_empty()
}

const FREE: &str = "pub(crate) fn read(o: Owned) -> u32 { o.n }";

#[test]
fn a_function_that_other_files_only_call_is_marked() {
    for other in [
        "",
        "use crate::Owned;\nfn go(o: Owned) -> u32 { crate::read(o) }",
        "use crate::Owned;\nfn go(o: Owned) -> u32 { crate::r#read(o) }",
        "use crate::Owned;\nfn go(o: Owned) -> usize { vec![crate::read(o)].len() }",
        "struct S;\nimpl S { fn read(&self) {} }\nfn go(s: S, read: u8) -> u8 { s.read(); read }",
        "fn read() {}\nfn go() { let p = read; p() }",
    ] {
        assert!(marked(FREE, other), "{other}");
    }
}

#[test]
fn a_pointer_taken_in_another_file_keeps_the_parameters() {
    for other in [
        "use crate::Owned;\nfn apply(f: fn(Owned) -> u32) {}\nfn go() { apply(crate::read) }",
        "fn go() { let p = crate::read; }",
        "fn go() { let p = crate::r#read; }",
        "use crate::read as other;",
        "fn go() { let v = vec![crate::read]; }",
        "macro_rules! keep { ($f:path) => { let p = $f; }; }\nfn go() { keep!(crate::read); }",
        "fn go() { let p = crate::read::<>; }",
    ] {
        assert!(!marked(FREE, other), "{other}");
    }
}

#[test]
fn a_pointer_to_a_short_associated_function_keeps_the_parameters() {
    let declared = "pub(crate) struct S;\nimpl S { pub(crate) fn read(o: Owned) -> u32 { o.n } }";
    assert!(marked(declared, "use crate::{Owned, S};\nfn go(o: Owned) -> u32 { S::read(o) }"));
    assert!(marked(declared, "struct T;\nimpl T { fn read() {} fn go() { let p = Self::read; let q = T::read; } }"));
    assert!(marked(declared, "struct T { read: u8 }\nfn go(t: T) -> u8 { let read = t.read; read }"));
    for other in ["use crate::S;\nfn go() { let p = S::read; }", "use crate::S as Renamed;\nfn go() { let p = Renamed::read; }", "use crate::S;\nfn go() { let v = vec![S::read]; }"] {
        assert!(!marked(declared, other), "{other}");
    }
    let own = "pub(crate) struct S;\nimpl S { pub(crate) fn read(o: Owned) -> u32 { o.n }\n fn go() { let p = Self::read; } }";
    assert!(!marked(own, ""));
}

#[test]
fn a_long_associated_function_is_followed_like_a_free_one() {
    let lib = "mod other;\npub(crate) struct Owned { pub(crate) n: u32 }\npub(crate) struct S;\nimpl S { pub(crate) fn read_it_all(o: Owned) -> u32 { o.n } }\n";
    let marked = |other: &str| {
        let probe = Probe::of(&[("src/lib.rs", lib), ("src/other.rs", other)], "src/lib.rs");
        !probe.notes_with("o:Owned", "needless-pass:").is_empty()
    };
    assert!(marked("use crate::{Owned, S};\nfn go(o: Owned) -> u32 { S::read_it_all(o) }"));
    assert!(!marked("use crate::S;\nfn go() { let p = S::read_it_all; }"));
}

/// Two packages of a workspace: `crates/aa`, which `crates/bb` depends on.
const WORKSPACE: (&str, &str) = ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
const FIRST: (&str, &str) = ("crates/aa/Cargo.toml", "[package]\nname = \"aa\"\nedition = \"2021\"\n");
const SECOND: (&str, &str) = ("crates/bb/Cargo.toml", "[package]\nname = \"bb\"\nedition = \"2021\"\n[dependencies]\naa = { path = \"../aa\" }\n");

/// Whether `o:Owned` of `read` in the package `bb` is marked, with `macros` as the package `aa`
/// that it depends on and `other` as another file of `bb`.
fn marked_with_macro(macros: &str, other: &str) -> bool {
    let lib = "mod other;\npub(crate) struct Owned { pub(crate) n: u32 }\npub(crate) fn read(o: Owned) -> u32 { o.n }\n";
    let files = [("crates/aa/src/lib.rs", macros), ("crates/bb/src/lib.rs", lib), ("crates/bb/src/other.rs", other)];
    let probe = Probe::in_packages(&[WORKSPACE, FIRST, SECOND], &files, "crates/bb/src/lib.rs");
    !probe.notes_with("o:Owned", "needless-pass:").is_empty()
}

#[test]
fn a_function_handed_to_a_macro_of_another_crate_keeps_its_parameters() {
    let keep = "#[macro_export]\nmacro_rules! keep { ($f:path) => { let _p = $f; }; }";
    assert!(!marked_with_macro(keep, "fn go() { aa::keep!(crate::read); }"));
}

/// The analyzer looks for a name only where it is written, so a pointer that only the definition of
/// a macro of another crate spells is not seen.
#[test]
fn a_function_that_only_the_definition_of_a_macro_of_another_crate_spells_is_not_followed() {
    let take = "#[macro_export]\nmacro_rules! take { () => { let _p = crate::read; }; }";
    assert!(marked_with_macro(take, "fn go() { aa::take!(); }"));
}

/// Whether `pub fn read` of the package `aa`, used by `user` in `bb` and by the files of `third`,
/// is marked.
fn public_marked(user: &str, third: &str) -> bool {
    const THIRD: (&str, &str) = ("crates/cc/Cargo.toml", "[package]\nname = \"cc\"\nedition = \"2021\"\n[dependencies]\nbb = { path = \"../bb\" }\n");
    let lib = "pub struct Owned { pub n: u32 }\npub fn read(o: Owned) -> u32 { o.n }\n";
    let files = [("crates/aa/src/lib.rs", lib), ("crates/bb/src/lib.rs", user), ("crates/cc/src/lib.rs", third)];
    let probe = Probe::in_packages(&[WORKSPACE, FIRST, SECOND, THIRD], &files, "crates/aa/src/lib.rs");
    !probe.notes_with("o:Owned", "needless-pass:").is_empty()
}

#[test]
fn a_public_function_keeps_its_parameters_whoever_in_a_dependent_crate_uses_it() {
    assert!(!public_marked("", ""), "public in a library");
    assert!(!public_marked("fn go(o: aa::Owned) -> u32 { aa::read(o) }", ""));
    assert!(!public_marked("fn go() { let p = aa::read; }", ""));
    assert!(!public_marked("pub use aa::read;", "fn go() { let p = bb::read; }"));
}
