//! #1406: an edit of a Rust body that changes only what a name resolves to, the name spelled as
//! often as before and declared in other files, leaves no cached result of those files stale.

use crate::project::{check, project, Run};

const CARGO: (&str, &str) = ("Cargo.toml", "[package]\nname = \"shop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const MAIN: (&str, &str) = ("src/main.rs", "mod a;\nmod b;\nmod user;\nmod owner;\n\npub(crate) struct Big(pub String);\n\nfn main() {\n    user::go();\n}\n");

const DEAD: &str = "rust.dead-code";
const IMPORTS: &str = "rust.unused-imports";
const BY_VALUE: &str = "rust.needless-pass-by-value";

/// A free function `helper`, as both `a.rs` and `b.rs` declare it, and the same as a method.
const FREE: &str = "pub(crate) fn helper(big: crate::Big) -> usize {\n    big.0.len()\n}\n";
const METHOD: &str = "pub(crate) struct Shell;\n\nimpl Shell {\n    pub(crate) fn helper(big: crate::Big) -> usize {\n        big.0.len()\n    }\n\n    pub(crate) fn get(&self) -> u8 {\n        1\n    }\n}\n";

/// The body of the edited function before and after, under the name of the case.
type Case = (&'static str, &'static str, &'static str);

/// What each case of `cases` gets wrong: the warm run differs from the cold one, or the edit does
/// not change the findings that it is here to change.
fn stale(rules: &[&str], files: &[(&str, &str)], edited: (&str, &str), cases: &[Case], changes: bool) -> Vec<String> {
    let mut wrong = Vec::new();
    for rule in rules {
        for (case, before, after) in cases {
            let (first, warm, cold) = runs(rule, files, edited, before, after);
            if warm.findings != cold.findings {
                wrong.push(format!("{rule} {case}: warm {:?} cold {:?}", places(&warm), places(&cold)));
            } else if (places(&first) != places(&cold)) != changes {
                wrong.push(format!("{rule} {case}: the edit gave {:?} and then {:?}", places(&first), places(&cold)));
            }
        }
    }
    wrong
}

/// The full check before the edit, the warm one after it and a cold one of the edited crate. The
/// edited file is `head` with `@` replaced by the body.
fn runs(rule: &str, files: &[(&str, &str)], (path, head): (&str, &str), before: &str, after: &str) -> (Run, Run, Run) {
    let select = format!("preset = \"none\"\ninclude = [\"{rule}\"]");
    let of = |body: &str| {
        let text = head.replace('@', body);
        let mut all = vec![CARGO, MAIN];
        all.extend_from_slice(files);
        all.push((path, text.as_str()));
        project("**/*.rs", &select, "", &all)
    };
    let warm = of(before);
    let first = check(&warm, &[]);
    warm.write(path, &head.replace('@', after));
    let second = check(&warm, &[]);
    (first, second, check(&of(after), &[]))
}

fn places(run: &Run) -> Vec<String> {
    run.findings.iter().map(|finding| format!("{}:{}", finding["file"].as_str().unwrap_or_default().replace('\\', "/"), finding["line"])).collect()
}

const USER: (&str, &str) = ("src/user.rs", "use crate::{a, b};\n\npub fn go() {\n    @\n}\n");
const NO_OWNER: (&str, &str) = ("src/owner.rs", "");

#[test]
fn a_local_use_or_a_path_that_changes_what_a_free_function_name_means() {
    let cases: [Case; 5] = [
        ("use", "use crate::a::helper;\n    let _f = helper;", "use crate::b::helper;\n    let _f = helper;"),
        ("glob", "use crate::a::*;\n    let _f = helper;", "use crate::b::*;\n    let _f = helper;"),
        ("path", "let _f = crate::a::helper;", "let _f = crate::b::helper;"),
        ("super", "let _f = super::a::helper;", "let _f = super::b::helper;"),
        ("self", "let _f = self::a::helper;", "let _f = self::b::helper;"),
    ];
    let files = [("src/a.rs", FREE), ("src/b.rs", FREE), NO_OWNER];
    assert_eq!(stale(&[DEAD, BY_VALUE], &files, USER, &cases, true), Vec::<String>::new());
}

#[test]
fn a_local_use_or_a_path_that_changes_what_a_method_name_means() {
    let cases: [Case; 7] = [
        ("use", "use crate::a::Shell;\n    let _f = Shell::helper;", "use crate::b::Shell;\n    let _f = Shell::helper;"),
        ("glob", "use crate::a::*;\n    let _f = Shell::helper;", "use crate::b::*;\n    let _f = Shell::helper;"),
        ("rename", "use crate::a::Shell as One;\n    use crate::b::Shell as Two;\n    let _f = One::helper;", "use crate::a::Shell as Two;\n    use crate::b::Shell as One;\n    let _f = One::helper;"),
        ("alias", "type S = crate::a::Shell;\n    let _f = S::helper;", "type S = crate::b::Shell;\n    let _f = S::helper;"),
        ("path", "let _f = crate::a::Shell::helper;", "let _f = crate::b::Shell::helper;"),
        ("super", "let _f = super::a::Shell::helper;", "let _f = super::b::Shell::helper;"),
        ("self", "let _f = self::a::Shell::helper;", "let _f = self::b::Shell::helper;"),
    ];
    let files = [("src/a.rs", METHOD), ("src/b.rs", METHOD), NO_OWNER];
    assert_eq!(stale(&[BY_VALUE], &files, USER, &cases, true), Vec::<String>::new());
}

/// A method call resolves by the type of its receiver, but it is a call whatever it resolves to,
/// and no fact decides whether a method is dead: the edit changes no finding.
#[test]
fn a_receiver_whose_type_changes_leaves_no_result_stale() {
    let cases: [Case; 1] = [("receiver", "let x = crate::a::Shell;\n    x.get();", "let x = crate::b::Shell;\n    x.get();")];
    let files = [("src/a.rs", METHOD), ("src/b.rs", METHOD), NO_OWNER];
    assert_eq!(stale(&[DEAD, BY_VALUE], &files, USER, &cases, false), Vec::<String>::new());
}

/// `owner.rs` holds what `helper` is in the module; its child reads it through `use super::*`.
const CHILD: (&str, &str) = ("src/owner/child.rs", "use super::*;\n\nmacro_rules! bind {\n    ($name:ident) => {\n        let $name = 0u8;\n    };\n}\n\npub fn go() {\n    @\n}\n");
const SHADOWS: [Case; 6] = [
    ("let", "let _f = helper;\n    let helper = 0u8;", "let helper = 0u8;\n    let _f = helper;"),
    ("parameter", "fn one(helper: u8) {}\n    fn two(x: u8) {\n        let _f = helper;\n    }", "fn one(x: u8) {}\n    fn two(helper: u8) {\n        let _f = helper;\n    }"),
    ("closure", "let _a = |helper: u8| 0u8;\n    let _b = |x: u8| helper;", "let _a = |x: u8| 0u8;\n    let _b = |helper: u8| helper;"),
    ("nested fn", "{\n        fn helper() {}\n    }\n    let _f = helper;", "{}\n    fn helper() {}\n    let _f = helper;"),
    ("match", "match 0u8 {\n        helper => {}\n    }\n    match 0u8 {\n        x => drop(helper),\n    }", "match 0u8 {\n        x => {}\n    }\n    match 0u8 {\n        helper => drop(helper),\n    }"),
    ("macro", "let _f = helper;\n    bind!(helper);", "bind!(helper);\n    let _f = helper;"),
];

#[test]
fn a_binding_that_shadows_a_free_function_of_another_file() {
    let dead = ("src/owner.rs", "mod child;\n\nfn helper() -> u8 {\n    1\n}\n");
    let by_value = ("src/owner.rs", "mod child;\n\nfn helper(big: crate::Big) -> usize {\n    big.0.len()\n}\n\npub fn run() {\n    helper(crate::Big(String::new()));\n}\n");
    let imported = ("src/owner.rs", "use crate::a::helper;\n\nmod child;\n");
    let a = ("src/a.rs", FREE);
    let mut wrong = stale(&[DEAD], &[a, ("src/b.rs", ""), dead], CHILD, &SHADOWS, true);
    wrong.extend(stale(&[BY_VALUE], &[("src/a.rs", ""), ("src/b.rs", ""), by_value], CHILD, &SHADOWS, true));
    wrong.extend(stale(&[IMPORTS], &[a, ("src/b.rs", ""), imported], CHILD, &SHADOWS, true));
    assert_eq!(wrong, Vec::<String>::new());
}

#[test]
fn a_local_use_or_a_path_that_stops_using_an_import_of_another_file() {
    let cases: [Case; 3] = [
        ("rename", "use super::helper as one;\n    let _f = one;", "use crate::b::helper as one;\n    let _f = one;"),
        ("glob", "use super::*;\n    let _f = helper;", "use crate::b::*;\n    let _f = helper;"),
        ("path", "let _f = super::helper;", "let _f = crate::b::helper;"),
    ];
    let files = [("src/a.rs", FREE), ("src/b.rs", FREE), ("src/owner.rs", "use crate::a::helper;\n\nmod child;\n")];
    let child = ("src/owner/child.rs", "pub fn go() {\n    @\n}\n");
    assert_eq!(stale(&[IMPORTS], &files, child, &cases, true), Vec::<String>::new());
}

/// A name that a format string captures is a use of it, though no token spells it.
#[test]
fn a_format_capture_that_starts_using_a_constant_of_another_file() {
    let owner = ("src/owner.rs", "mod child;\n\nconst LIMIT: u8 = 1;\n");
    let files = [("src/a.rs", ""), ("src/b.rs", ""), owner];
    let cases: [Case; 1] = [("capture", "let x = 0u8;\n    println!(\"{x}\");", "let x = 0u8;\n    println!(\"{LIMIT}\");")];
    assert_eq!(stale(&[DEAD], &files, CHILD, &cases, true), Vec::<String>::new());
}

/// An `async fn` is reported only while every call awaits it, which a body of another file decides
/// without changing how often it spells the name or what the name means.
#[test]
fn a_call_in_another_file_that_stops_awaiting_an_async_function() {
    let owner = ("src/owner.rs", "pub(crate) async fn helper(big: crate::Big) -> usize {\n    big.0.len()\n}\n\npub(crate) struct Shell;\n\nimpl Shell {\n    pub(crate) async fn serve(&self, big: crate::Big) -> usize {\n        big.0.len()\n    }\n}\n");
    let files = [("src/a.rs", ""), ("src/b.rs", ""), owner];
    let user = ("src/user.rs", "pub async fn go(big: crate::Big, other: crate::Big) {\n    @\n}\n");
    let cases: [Case; 2] = [
        ("function", "crate::owner::helper(big).await;\n    crate::owner::Shell.serve(other).await;", "let _f = crate::owner::helper(big);\n    crate::owner::Shell.serve(other).await;"),
        ("method", "crate::owner::helper(big).await;\n    crate::owner::Shell.serve(other).await;", "crate::owner::helper(big).await;\n    let _f = crate::owner::Shell.serve(other);"),
    ];
    assert_eq!(stale(&[BY_VALUE], &files, user, &cases, true), Vec::<String>::new());
}
