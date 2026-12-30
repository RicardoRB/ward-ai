use super::super::{Part, Project, eviction, workspace};
use kept::Kept;
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult, ProjectContext, WorkLimit};
use ward_analysis_api::domain::types::{Resolved, SpanFacts};

#[path = "../../../../tests/support/kept.rs"]
mod kept;

struct NoFrontend;

impl LanguageFrontend for NoFrontend {
    fn parse(&self, _: &SourceUnit) -> ParseResult {
        ParseResult { tree: SyntaxNode::leaf("x", Span::new(1, 1, 1, 1, 0, 0).expect("span")), diagnostics: Vec::new() }
    }
}

type Files = Vec<(&'static str, String)>;
type Facts = BTreeMap<String, SpanFacts>;

fn project(files: &Files, cache: Option<&Arc<Kept>>) -> Project {
    let units: Vec<SourceUnit> = files.iter().map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Rust, text.as_str()).expect("unit")).collect();
    let manifests = BTreeMap::from([("Cargo.toml".to_owned(), "[package]\nname = \"x\"\nedition = \"2021\"\n".to_owned())]);
    let mut context = ProjectContext::new(units.clone(), manifests, Arc::new(NoFrontend), Arc::new(WorkLimit::serial()));
    if let Some(cache) = cache {
        context = context.with_cache(cache.clone());
    }
    Project::new(units, &context, workspace::library_directory, eviction::ANSWERS_PER_RELEASE)
}

fn facts(project: &Project, path: &str, part: Part) -> Facts {
    project.answers(path, part).map(|answer| (*answer).clone()).unwrap_or_default()
}

/// The facts of both parts of every file.
fn all_facts(files: &Files, cache: Option<&Arc<Kept>>) -> Vec<(&'static str, &'static str, Facts)> {
    let project = project(files, cache);
    files.iter().flat_map(|(path, _)| [Part::Resolution, Part::Typed].map(|part| (*path, part.name(), facts(&project, path, part)))).collect()
}

/// The lines of the items whose bodies are left out of the file at `path`, after a question.
fn left_out_lines(files: &Files, path: &str) -> Vec<usize> {
    let project = project(files, None);
    let _ = facts(&project, path, Part::Typed);
    let session = project.session().expect("session");
    let text = &files.iter().find(|(known, _)| *known == path).expect("file").1;
    let ranges = session.left_out().expect("settled").file(session.files[path]).map(|file| file.ranges.clone()).unwrap_or_default();
    ranges.iter().map(|range| 1 + text[..range.start].matches('\n').count()).collect()
}

/// A macro whose every use writes a closure and three untyped literals under three operators.
const CHECK: &str = "macro_rules! check {\n    ($ok:ident, $n:expr) => {\n        let ask = |mask| mask == 1 << 5;\n        $ok &= ask($n);\n    };\n}\n";

/// Enough uses of [`CHECK`] for the limit, and few enough for none.
const HEAVY: usize = 300;
const LIGHT: usize = 3;

fn checks(uses: usize) -> String {
    "    check!(ok, 6);\n".repeat(uses)
}

/// `head {`, the lines of `first`, `uses` checks and the value `ok`.
fn function(head: &str, first: &str, uses: usize) -> String {
    format!("{head} {{\n{first}    let mut ok = true;\n{}    ok\n}}\n", checks(uses))
}

/// The line a key starts on.
fn line(key: &str) -> usize {
    key.split(':').next().and_then(|line| line.parse().ok()).expect("a key")
}

fn lines_of(facts: &Facts, keep: impl Fn(usize) -> bool) -> Facts {
    facts.iter().filter(|(key, _)| keep(line(key))).map(|(key, facts)| (key.clone(), facts.clone())).collect()
}

fn marked(facts: &Facts, wanted: &Resolved) -> Vec<usize> {
    let mut lines: Vec<usize> = facts.iter().filter(|(_, facts)| facts.more.resolved.contains(wanted)).map(|(key, _)| line(key)).collect();
    lines.sort_unstable();
    lines
}

fn notes(facts: &Facts, note: &str) -> Vec<usize> {
    facts.iter().filter(|(_, facts)| facts.annotations.iter().any(|known| known.starts_with(note))).map(|(key, _)| line(key)).collect()
}

fn line_of(text: &str, wanted: &str) -> usize {
    1 + text[..text.find(wanted).expect("the text")].matches('\n').count()
}

fn available() -> bool {
    workspace::library_directory().is_some()
}

#[test]
fn a_body_over_the_limit_gives_no_facts_and_the_rest_of_the_file_keeps_its_own() {
    if !available() {
        return;
    }
    let before = format!("{CHECK}pub fn before(v: Vec<u8>) -> usize {{\n    v.len()\n}}\n");
    let nested = "    fn nested(text: &str) -> usize {\n        text.len()\n    }\n";
    let file = |uses| vec![("src/lib.rs", format!("{before}{}", function("pub fn big(seed: String) -> bool", nested, uses)))];
    let big = file(HEAVY);
    let text = &big[0].1;
    let (start, inner) = (line_of(text, "pub fn big"), line_of(text, "fn nested"));
    assert_eq!(left_out_lines(&big, "src/lib.rs"), [start, inner + 2], "the item without the function it declares");
    assert!(left_out_lines(&file(LIGHT), "src/lib.rs").is_empty());
    let (heavy, light) = (facts(&project(&big, None), "src/lib.rs", Part::Typed), facts(&project(&file(LIGHT), None), "src/lib.rs", Part::Typed));
    let outside = |line| line < start || (inner..inner + 3).contains(&line);
    assert_eq!(lines_of(&heavy, outside), lines_of(&light, outside));
    assert!(!lines_of(&heavy, |line| line < start).is_empty());
    assert!(!lines_of(&heavy, |line| (inner..inner + 3).contains(&line)).is_empty(), "the nested function keeps its facts");
    assert!(lines_of(&heavy, |line| !outside(line)).is_empty(), "{:?}", lines_of(&heavy, |line| !outside(line)));
    assert!(!lines_of(&light, |line| !outside(line)).is_empty());
}

#[test]
fn nothing_that_a_left_out_body_uses_is_reported_unused() {
    if !available() {
        return;
    }
    let declared = "mod other;\nuse std::rc::Rc;\nuse std::cell::Cell;\nuse std::fmt::Write;\nuse other::Named;\nfn helper() -> u8 {\n    1\n}\nconst LIMIT: u8 = 2;\nstatic WIDTH: u8 = 3;\nstruct Held;\nfn unused() {}\n";
    let uses = "    let _ = (Rc::new(1u8), Cell::new(2u8), helper(), LIMIT, WIDTH, Held);\n    let mut text = String::new();\n    let _ = Write::write_str(&mut text, \"a\");\n    let _ = Named::default();\n    let _pointer = other::takes;\n    fn inner_unused() {}\n    const INNER: u8 = 1;\n    let _ = INNER;\n";
    let other = "#[derive(Default)]\npub struct Named;\npub(crate) fn takes(value: String) -> usize {\n    value.len()\n}\n";
    let files = |uses: &str| vec![("src/lib.rs", format!("{declared}{CHECK}{}", function("pub fn big(seed: String) -> bool", uses, HEAVY))), ("src/other.rs", other.to_owned())];
    let heavy = files(uses);
    let project_of_heavy = project(&heavy, None);
    let names = facts(&project_of_heavy, "src/lib.rs", Part::Resolution);
    assert_eq!(marked(&names, &Resolved::UnusedImport), Vec::<usize>::new());
    assert_eq!(marked(&names, &Resolved::UnusedItem), [line_of(&heavy[0].1, "fn unused"), line_of(&heavy[0].1, "fn inner_unused")], "only what nothing names");
    let typed = facts(&project_of_heavy, "src/lib.rs", Part::Typed);
    assert!(notes(&typed, "needless-pass:").is_empty(), "the parameter of the left-out function");
    assert!(notes(&facts(&project_of_heavy, "src/other.rs", Part::Typed), "needless-pass:").is_empty(), "a pointer is taken in the left-out body");
    let without = files("    let _ = 1u8;\n");
    let project_of_without = project(&without, None);
    assert_eq!(notes(&facts(&project_of_without, "src/other.rs", Part::Typed), "needless-pass:"), [line_of(other, "pub(crate) fn takes")], "the control: no body takes a pointer");
    assert!(!marked(&facts(&project_of_without, "src/lib.rs", Part::Resolution), &Resolved::UnusedImport).is_empty());
}

#[test]
fn what_a_left_out_body_says_about_a_constant_or_a_function_is_not_taken_as_absent() {
    if !available() {
        return;
    }
    let declared = "const RATIO: u8 = 3;\npub fn wide() -> u32 {\n    RATIO as u32\n}\npub fn collect() {\n    let mut kept = Vec::new();\n    fill(&mut kept);\n}\n";
    let file = |uses| {
        let filled = format!("fn fill(out: &mut Vec<u8>) {{\n    let mut ok = true;\n    let _total = out.len() + usize::from(RATIO);\n{}}}\n", checks(uses));
        vec![("src/lib.rs", format!("{declared}{CHECK}{filled}"))]
    };
    let heavy = facts(&project(&file(HEAVY), None), "src/lib.rs", Part::Typed);
    assert!(notes(&heavy, "usage:needless-type-cast").is_empty(), "the body uses the constant as it is");
    assert!(notes(&heavy, "usage:collection-never-read").is_empty(), "the body may read the collection");
}

/// The functions, constants and statics whose values the other file uses: their head and the value
/// their body ends with.
const GIVING: [(&str, &str); 5] = [
    ("pub fn make() -> impl Copy", "7u8"),
    ("pub const fn width() -> usize", "3"),
    ("pub async fn later() -> bool", "ok"),
    ("pub const WIDTH: usize =", "3"),
    ("pub static SIZE: usize =", "3"),
];

/// Uses every value of [`GIVING`].
const USER: &str = "pub fn run() {
    let made = crate::a::make();
    let copy = made.clone();
    drop(made);
    let _ = copy;
    let array = [0u8; crate::a::width()];
    let other = array.clone();
    let _ = (array, other);
    let later = crate::a::later();
    drop(later);
    let wide = [0u8; crate::a::WIDTH];
    let again = wide.clone();
    let _ = (wide, again, crate::a::WIDTH.min(2), crate::a::SIZE.max(2));
}
";

/// The facts of a file that uses values of left-out bodies say nothing that those of the same
/// project with small bodies do not.
#[test]
fn a_value_that_comes_out_of_a_left_out_body_is_unknown_and_never_wrong() {
    if !available() {
        return;
    }
    let file = |uses: usize| {
        let body = |(head, value): &(&str, &str)| {
            let end = if head.ends_with('=') { ";" } else { "" };
            format!("{head} {{\n    let mut ok = true;\n{}    {value}\n}}{end}\n", checks(uses))
        };
        vec![("src/lib.rs", "#[macro_use]\nmod checks;\nmod a;\nmod b;\n".to_owned()), ("src/checks.rs", CHECK.to_owned()), ("src/a.rs", GIVING.iter().map(body).collect()), ("src/b.rs", USER.to_owned())]
    };
    assert_eq!(left_out_lines(&file(HEAVY), "src/a.rs").len(), GIVING.len());
    let (heavy, light) = (project(&file(HEAVY), None), project(&file(LIGHT), None));
    for part in [Part::Resolution, Part::Typed] {
        let mut small = facts(&light, "src/b.rs", part);
        for (key, found) in facts(&heavy, "src/b.rs", part) {
            let known = small.remove(&key).unwrap_or_default();
            assert!(found.ty.is_none() || found.ty == known.ty, "{key}: {:?} for {:?}", found.ty, known.ty);
            assert!(found.constant.is_none() || found.constant == known.constant, "{key}");
            assert!(found.more.resolved.iter().all(|fact| known.more.resolved.contains(fact)), "{key}: {:?}", found.more.resolved);
            assert!(found.annotations.iter().all(|note| known.annotations.contains(note)), "{key}: {:?} for {:?}", found.annotations, known.annotations);
        }
    }
}

/// The facts after the edit from `before` to `after` with the cache of the first run are those of a
/// first run.
fn warm_equals_cold(before: &Files, after: &Files) {
    let cache = Arc::new(Kept::default());
    let first = all_facts(before, Some(&cache));
    assert!(first == all_facts(before, None), "the first run");
    let warm = all_facts(after, Some(&cache));
    for (warm, cold) in warm.iter().zip(all_facts(after, None)) {
        assert_eq!(warm, &cold);
    }
}

/// A library whose `user.rs` holds `uses` checks of the macro `check`, which `checks.rs` holds, and
/// uses an item of `items.rs`, as `other.rs` could.
fn crossing(check: &str, uses: usize) -> Files {
    let user = format!("use crate::items::{{Marker, limit}};\n{}", function("pub fn big() -> bool", "    let _ = (Marker, limit(), crate::items::takes);\n", uses));
    vec![
        ("src/lib.rs", "#[macro_use]\nmod checks;\nmod items;\nmod other;\nmod user;\n".to_owned()),
        ("src/checks.rs", check.to_owned()),
        ("src/items.rs", "pub(crate) struct Marker;\npub(crate) fn limit() -> u8 {\n    1\n}\npub(crate) fn takes(value: String) -> usize {\n    value.len()\n}\n".to_owned()),
        ("src/other.rs", "pub fn run() -> usize {\n    crate::items::takes(String::new())\n}\n".to_owned()),
        ("src/user.rs", user),
    ]
}

#[test]
fn an_edit_of_a_macro_in_another_file_that_crosses_the_limit_leaves_no_stale_fact() {
    if !available() {
        return;
    }
    let light = "macro_rules! check {\n    ($ok:ident, $n:expr) => {\n        $ok &= $n == 6;\n    };\n}\n";
    assert!(left_out_lines(&crossing(light, HEAVY), "src/user.rs").is_empty());
    assert!(!left_out_lines(&crossing(CHECK, HEAVY), "src/user.rs").is_empty());
    warm_equals_cold(&crossing(light, HEAVY), &crossing(CHECK, HEAVY));
    warm_equals_cold(&crossing(CHECK, HEAVY), &crossing(light, HEAVY));
}

#[test]
fn an_edit_of_the_body_that_crosses_the_limit_leaves_no_stale_fact() {
    if !available() {
        return;
    }
    warm_equals_cold(&crossing(CHECK, LIGHT), &crossing(CHECK, HEAVY));
    warm_equals_cold(&crossing(CHECK, HEAVY), &crossing(CHECK, LIGHT));
}

#[test]
fn a_body_the_bound_overrates_is_counted_and_kept() {
    if !available() {
        return;
    }
    let recursive = "macro_rules! last {\n    ($x:expr) => {\n        $x\n    };\n    ($x:expr, $($rest:expr),+) => {\n        last!($($rest),+)\n    };\n}\npub fn run() -> u8 {\n    last!(1, 2)\n}\n";
    let files = vec![("src/lib.rs", recursive.to_owned())];
    assert!(!project(&files, None).surfaces().heavy().is_empty());
    assert!(left_out_lines(&files, "src/lib.rs").is_empty());
}

/// What settling the run of `files` with `cache` counts, and the lines it leaves out of each file.
fn settled(files: &Files, cache: &Arc<Kept>) -> (Vec<String>, Vec<(&'static str, usize)>) {
    let (counted, _, lines) = settled_and_asked(files, cache);
    (counted, lines)
}

/// [`settled`], with the files that had no counts.
fn settled_and_asked(files: &Files, cache: &Arc<Kept>) -> (Vec<String>, Vec<String>, Vec<(&'static str, usize)>) {
    let project = project(files, Some(cache));
    let session = project.session().expect("session");
    let left_out = project.settled(session);
    let lines = files.iter().flat_map(|(path, text)| {
        let ranges = left_out.file(session.files[*path]).map(|file| file.ranges.clone()).unwrap_or_default();
        ranges.into_iter().map(|range| (*path, 1 + text[..range.start].matches('\n').count()))
    });
    let decision = project.decided();
    (decision.counted.iter().cloned().collect(), decision.asked.iter().cloned().collect(), lines.collect())
}

/// Two files with a candidate body each, `uses` checks in the first, and one without a candidate.
fn two_candidates(uses: usize, second: &str, third: &str) -> Files {
    vec![
        ("src/lib.rs", "#[macro_use]\nmod checks;\nmod a;\nmod b;\nmod c;\n".to_owned()),
        ("src/checks.rs", CHECK.to_owned()),
        ("src/a.rs", function("pub fn first() -> bool", "", uses)),
        // The recursive macro makes the second body a candidate that is within the limit.
        ("src/b.rs", format!("macro_rules! last {{\n    ($x:expr) => {{\n        $x\n    }};\n    (@) => {{\n        last!(@)\n    }};\n}}\npub fn second() -> u8 {{\n{second}    last!(1)\n}}\n")),
        ("src/c.rs", third.to_owned()),
    ]
}

#[test]
fn a_file_that_no_module_names_is_asked_once() {
    if !available() {
        return;
    }
    let cache = Arc::new(Kept::default());
    let mut files = two_candidates(HEAVY, "", "");
    files.push(("src/orphan.rs", format!("{CHECK}{}", function("pub fn lost() -> bool", "", HEAVY))));
    let first = settled_and_asked(&files, &cache);
    assert_eq!((first.0, first.1), (vec!["src/a.rs".to_owned(), "src/b.rs".to_owned()], vec!["src/a.rs".to_owned(), "src/b.rs".to_owned(), "src/orphan.rs".to_owned()]), "no body of the orphan is counted");
    let again = settled_and_asked(&files, &cache);
    assert_eq!((again.0, again.1), (Vec::new(), Vec::new()), "every count is kept");
}

#[test]
fn a_file_is_counted_again_only_when_its_count_can_have_changed() {
    if !available() {
        return;
    }
    let cache = Arc::new(Kept::default());
    let first = settled(&two_candidates(HEAVY, "", ""), &cache);
    assert_eq!(first.0, ["src/a.rs", "src/b.rs"]);
    assert_eq!(first.1, [("src/a.rs", 1)]);
    let again = settled(&two_candidates(HEAVY, "", ""), &cache);
    assert_eq!((again.0, again.1), (Vec::new(), first.1.clone()), "a second run counts nothing and blanks the same");
    assert_eq!(settled(&two_candidates(HEAVY, "    let _ = 1;\n", ""), &cache).0, ["src/b.rs"], "an edit of one file");
    let added = settled(&two_candidates(HEAVY, "", "pub fn added(x: u8) -> u8 {\n    x\n}\npub struct Added;\n"), &cache);
    assert_eq!((added.0, added.1), (Vec::new(), first.1), "a function added to another file");
}

/// The counts kept for `before` are not used for `after`, and the facts are those of a first run.
fn counted_again(before: &Files, after: &Files, left_out: [bool; 2]) {
    let cache = Arc::new(Kept::default());
    assert_eq!(!settled(before, &cache).1.is_empty(), left_out[0], "before");
    let warm = settled(after, &cache);
    assert!(warm.0.contains(&"src/user.rs".to_owned()), "{:?}", warm.0);
    assert_eq!(!warm.1.is_empty(), left_out[1], "after");
    warm_equals_cold(before, after);
}

/// A macro of the same shape as [`CHECK`] that writes nothing the limit counts. Its second arm, which
/// nothing uses, expands itself, so the bodies that use it are candidates all the same.
const PLAIN: &str = "macro_rules! check {\n    ($ok:ident, $n:expr) => {\n        $ok &= $n;\n    };\n    (@) => {\n        check!(@)\n    };\n}\n";

#[test]
fn an_edit_of_a_macro_of_another_file_counts_again() {
    if !available() {
        return;
    }
    counted_again(&crossing(PLAIN, HEAVY), &crossing(CHECK, HEAVY), [false, true]);
    counted_again(&crossing(CHECK, HEAVY), &crossing(PLAIN, HEAVY), [true, false]);
}

#[test]
fn an_import_that_changes_which_macro_a_name_means_counts_again() {
    if !available() {
        return;
    }
    let files = |chosen: &str| {
        let named = |body: &str| format!("{body}pub(crate) use check;\n");
        vec![
            ("src/lib.rs", "mod heavy;\nmod light;\nmod choose;\nmod user;\n".to_owned()),
            ("src/heavy.rs", named(CHECK)),
            ("src/light.rs", named(PLAIN)),
            ("src/choose.rs", format!("pub(crate) use crate::{chosen}::check;\n")),
            ("src/user.rs", format!("use crate::choose::check;\n{}", function("pub fn big() -> bool", "", HEAVY))),
        ]
    };
    counted_again(&files("light"), &files("heavy"), [false, true]);
    counted_again(&files("heavy"), &files("light"), [true, false]);
}

#[test]
fn an_edit_of_a_macro_that_a_body_defines_counts_again() {
    if !available() {
        return;
    }
    let files = |check: &str| vec![("src/lib.rs", "mod user;\n".to_owned()), ("src/user.rs", function("pub fn big() -> bool", check, HEAVY))];
    counted_again(&files(PLAIN), &files(CHECK), [false, true]);
    counted_again(&files(CHECK), &files(PLAIN), [true, false]);
}

/// [`crossing`] with a private constant that nothing uses and a function that takes a `String` it
/// only reads; the body spells both names as locals of its own.
fn crossing_with_namesakes(check: &str, uses: usize) -> Files {
    let mut files = crossing(check, uses);
    let user = files.pop().expect("the user").1;
    files.push(("src/user.rs", user.replace("    let mut ok = true;\n", "    let spare = 1u8;\n    let owned = 2u8;\n    let mut ok = true;\n")));
    for (path, text) in &mut files {
        match *path {
            "src/items.rs" => text.push_str("const spare: u8 = 0;\npub(crate) fn owned(value: String) -> usize {\n    value.len()\n}\n"),
            "src/other.rs" => text.push_str("pub fn more() -> usize {\n    crate::items::owned(String::new())\n}\n"),
            _ => {}
        }
    }
    files
}

/// `files` with one use of the macro written another way.
fn edited(mut files: Files) -> Files {
    for (path, text) in &mut files {
        if *path == "src/user.rs" {
            *text = text.replacen("check!(ok, 6)", "check!(ok, 7)", 1);
        }
    }
    files
}

#[test]
fn a_candidate_that_is_kept_changes_no_fact_of_the_other_files() {
    if !available() {
        return;
    }
    let (candidate, none) = (crossing_with_namesakes(PLAIN, HEAVY), crossing_with_namesakes(CHECK, LIGHT));
    let (candidate_project, none_project) = (project(&candidate, None), project(&none, None));
    assert!(!candidate_project.surfaces().heavy().is_empty() && none_project.surfaces().heavy().is_empty());
    for path in ["src/items.rs", "src/other.rs"] {
        for part in [Part::Resolution, Part::Typed] {
            assert_eq!(facts(&candidate_project, path, part), facts(&none_project, path, part), "{path} {}", part.name());
        }
    }
    let spare = line_of(&candidate.iter().find(|(path, _)| *path == "src/items.rs").expect("items").1, "const spare");
    assert!(marked(&facts(&candidate_project, "src/items.rs", Part::Resolution), &Resolved::UnusedItem).contains(&spare));
    assert!(!notes(&facts(&candidate_project, "src/items.rs", Part::Typed), "needless-pass:").is_empty());
}

/// The key the facts of `src/items.rs` are kept under.
fn items_key(files: &Files, cache: &Arc<Kept>) -> String {
    let project = project(files, Some(cache));
    let unit = &project.units[project.positions["src/items.rs"]];
    project.stored_key(unit, Part::Typed)
}

#[test]
fn the_keys_of_the_other_files_follow_the_decision_and_not_the_body() {
    if !available() {
        return;
    }
    let cache = Arc::new(Kept::default());
    let key = |files: Files| items_key(&files, &cache);
    let of = |check, uses| key(crossing_with_namesakes(check, uses));
    assert_eq!(of(PLAIN, HEAVY), key(edited(crossing_with_namesakes(PLAIN, HEAVY))), "an edit of a candidate that is kept");
    assert_ne!(of(CHECK, LIGHT), of(CHECK, HEAVY), "the body crosses by its own edit");
    assert_eq!(of(CHECK, HEAVY), key(edited(crossing_with_namesakes(CHECK, HEAVY))), "an edit of a left-out body that mentions the same");
    assert_ne!(of(PLAIN, HEAVY), of(CHECK, HEAVY), "it crosses by an edit of a macro of another file");
}

#[test]
fn with_every_count_kept_the_keys_are_made_without_a_load() {
    if !available() {
        return;
    }
    let cache = Arc::new(Kept::default());
    let files = crossing_with_namesakes(CHECK, HEAVY);
    let first = items_key(&files, &cache);
    let again = project(&files, Some(&cache));
    let unit = &again.units[again.positions["src/items.rs"]];
    assert_eq!(again.stored_key(unit, Part::Typed), first);
    assert!(again.session.get().is_none(), "no load");
    assert!(!again.decided().over.is_empty());
    let plain = project(&crossing_with_namesakes(CHECK, LIGHT), Some(&cache));
    let unit = &plain.units[plain.positions["src/items.rs"]];
    plain.stored_key(unit, Part::Typed);
    assert!(plain.session.get().is_none(), "no candidate, no load");
}

#[test]
fn a_crossing_beside_names_that_the_body_spells_without_meaning_them_leaves_no_stale_fact() {
    if !available() {
        return;
    }
    let (heavy, kept) = (crossing_with_namesakes(CHECK, HEAVY), crossing_with_namesakes(PLAIN, HEAVY));
    warm_equals_cold(&kept, &heavy);
    warm_equals_cold(&heavy, &kept);
    warm_equals_cold(&crossing_with_namesakes(CHECK, LIGHT), &heavy);
    warm_equals_cold(&heavy, &crossing_with_namesakes(CHECK, LIGHT));
    warm_equals_cold(&kept, &edited(crossing_with_namesakes(PLAIN, HEAVY)));
    warm_equals_cold(&crossing_with_namesakes(CHECK, LIGHT), &kept);
}

/// The keys of every file wait for the counts, so a panic in one must not end the run.
#[test]
fn a_panic_of_the_analyzer_while_a_file_is_counted_leaves_that_file_uncounted() {
    assert_eq!(super::guarded("src/lib.rs", || 1), Some(1));
    assert_eq!(super::guarded("src/lib.rs", || -> u8 { panic!("the analyzer stops") }), None);
}
