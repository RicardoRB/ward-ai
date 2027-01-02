//! #1399: a TypeScript or JavaScript unit keys on what it reads of the files around it, not on
//! their text: warm and cold runs agree after each edit, and an edit analyses only the files that
//! read what it changed. A unit that reads the trees of related files, as a markup check does, is
//! also cached under them, so an undone edit gives the findings of the first text again.

use super::{Edit, Project, configuration, unchanged_run_builds_nothing};

#[path = "typescript_related_reads.rs"]
mod related_reads;

/// The file that the other files of the project import, directly or through `src/index.ts`.
const LIBRARY: &str = "export function load(): Uint8Array { return new Uint8Array(1); }\nexport function label(): string {\n  const text = 'a';\n  return text;\n}\nexport const TITLE: string = '<b>x</b>';\nexport const NAMES = { a: '<b>y</b>' };\n";

const PROJECT: [(&str, &str); 8] = [
    ("node_modules/typescript/lib/lib.esnext.full.d.ts", "interface Uint8Array { sort(): this }\ninterface Array<T> { sort(): this; length: number; [n: number]: T }\n"),
    ("package.json", "{\n  \"name\": \"shop\",\n  \"type\": \"module\"\n}\n"),
    ("src/index.ts", "export * from './lib';\n"),
    ("src/sort.ts", "import { load } from './index';\n\nload().sort();\n"),
    ("src/script.js", "import { load } from './lib.js';\n\nload().sort();\n"),
    ("src/View.vue", "<template><p/></template>\n<script lang=\"ts\">\nimport { load } from './lib';\n\nload().sort();\n</script>\n"),
    ("src/page.ts", "import { TITLE, NAMES } from './lib';\n\nexport function show(el: HTMLElement) {\n  el.innerHTML = TITLE;\n  el.outerHTML = NAMES.a;\n}\n"),
    ("src/alone.ts", "export const alone = 1;\n"),
];

const TYPED: &str = "typescript.require-array-sort-compare\", \"javascript.require-array-sort-compare";
const MARKUP: &str = "typescript.require-array-sort-compare\", \"javascript.require-array-sort-compare\", \"typescript.dom-xss";

/// One edit of the project, with the files a warm run analyses after it: without and with a rule
/// that reads the trees of related files.
struct Change {
    name: &'static str,
    edit: Edit,
    analysed: [usize; 2],
}

fn library(name: &'static str, from: &str, to: &str, analysed: [usize; 2]) -> Change {
    let text = LIBRARY.replace(from, to);
    assert_ne!(text, LIBRARY, "{name}");
    Change { name, edit: Edit::Write("src/lib.ts", text.leak()), analysed }
}

/// Each change is applied to the project as first written, so its count is its own.
fn changes() -> Vec<Change> {
    vec![
        library("comment on top", "export function load", "// The bytes.\nexport function load", [1, 1]),
        library("indentation", "  const text = 'a';\n  return text;", "      const text = 'a';\n      return text;", [1, 1]),
        library("body of a function no surface shows", "const text = 'a';", "const text = 'b';", [1, 2]),
        library("return type", "load(): Uint8Array { return new Uint8Array(1); }", "load(): number[] { return []; }", [6, 6]),
        library("constant written as markup", "'<b>x</b>';", "location.hash;", [1, 2]),
        library("later write of an object", "{ a: '<b>y</b>' };\n", "{ a: '<b>y</b>' };\nNAMES.a = location.hash;\n", [1, 2]),
        // The one thing read of the text of a related file: the names its comments declare.
        library("global comment", "export function load", "/* global host */\nexport function load", [6, 6]),
        library("renamed export", "export function load", "export function fetchAll", [6, 6]),
        Change { name: "added file", edit: Edit::Write("src/extra.ts", "export const extra = 2;\n"), analysed: [1, 1] },
        Change { name: "removed file", edit: Edit::Remove("src/lib.ts"), analysed: [5, 5] },
    ]
}

#[test]
fn typescript_units_are_analysed_again_only_for_what_they_read_of_an_edited_file() {
    for (markup, rules) in [TYPED, MARKUP].into_iter().enumerate() {
        let files = [PROJECT.as_slice(), &[("src/lib.ts", LIBRARY)]].concat();
        let base_project = Project::new(&files);
        for (path, text) in &configuration("src/**", rules) {
            base_project.write(path, text);
        }
        let mut measured = Vec::new();
        for change in changes() {
            let warm = base_project.cold();
            let (base, _) = warm.check();
            warm.apply(&change.edit);
            let (found, analysed) = warm.check();
            assert_eq!(found, warm.cold().check().0, "markup {markup}, {}: warm and cold differ", change.name);
            measured.push((change.name, analysed, change.analysed[markup], found != base));
            warm.write("src/lib.ts", LIBRARY);
            let (restored, _) = warm.check();
            assert_eq!(restored, warm.cold().check().0, "markup {markup}, {}, restored: warm and cold differ", change.name);
        }
        let wrong: Vec<_> = measured.iter().filter(|(_, analysed, expected, _)| analysed != expected).collect();
        assert!(wrong.is_empty(), "markup {markup}: (change, analysed, expected, findings changed) {wrong:?}; all {measured:?}");
    }
}

/// The same in a project of JavaScript files only. A JavaScript file reads no related tree: the
/// markup rule proves nothing through an import written in one, so it flags the write either way.
#[test]
fn javascript_units_are_analysed_again_only_for_what_they_read_of_an_edited_file() {
    let warm = Project::new(&JS_PROJECT);
    for (path, text) in &configuration("**/*.js", "javascript.dom-xss") {
        warm.write(path, text);
    }
    warm.check();
    for (text, analysed) in [("// The title.\nexport const TITLE = '<b>x</b>';\n", 1), ("  export const TITLE = '<b>x</b>';\n", 1), ("export const TITLE = location.hash;\n", 2)] {
        warm.write("lib.js", text);
        let (found, count) = warm.check();
        assert_eq!(found, warm.cold().check().0, "warm and cold differ after {text:?}");
        assert_eq!(count, analysed, "{text:?}: {found:?}");
    }
}

/// Writes the files of `edits`, then checks that the warm run agrees with a cold one, analyses
/// `analysed` files, and that an unchanged run after it builds nothing; the findings.
fn step(warm: &Project, name: &str, edits: &[(&str, &str)], analysed: usize) -> Vec<String> {
    edits.iter().for_each(|(path, text)| warm.write(path, text));
    let (found, count) = warm.check();
    assert_eq!(found, warm.cold().check().0, "{name}: warm and cold differ");
    assert_eq!(count, analysed, "{name}: {found:?}");
    unchanged_run_builds_nothing(warm, &found, name);
    found
}

/// A checked project of `files` with the rules `rules` over `glob`.
fn markup_project(files: &[(&str, &str)], glob: &str, rules: &str) -> Project {
    let project = Project::new(files);
    for (path, text) in &configuration(glob, rules) {
        project.write(path, text);
    }
    project.check();
    project
}

/// An edit, its undo and the edit again, first with nothing else changed and then beside an edit of
/// another file, so that each unit is read from its own entry and not through that of the run.
fn undone_and_redone(warm: &Project, (library, safe, unsafe_text): (&str, &str, &str), (other, edited): (&str, &str)) {
    let clean = step(warm, "first", &[], 0);
    let found = step(warm, "edit", &[(library, unsafe_text)], 2);
    assert_ne!(found, clean, "the edit changes the findings");
    assert_eq!(step(warm, "undo", &[(library, safe)], 0), clean);
    assert_eq!(step(warm, "redo", &[(library, unsafe_text)], 0), found);
    assert_eq!(step(warm, "undo beside another edit", &[(library, safe), (other, edited)], 1), clean);
    assert_eq!(step(warm, "redo beside it", &[(library, unsafe_text)], 0), found);
    assert_eq!(step(warm, "undo again", &[(library, safe)], 0), clean);
}

#[test]
fn an_undone_edit_of_a_typescript_constant_written_as_markup_gives_the_first_findings_again() {
    let files = [PROJECT.as_slice(), &[("src/lib.ts", LIBRARY)]].concat();
    let warm = markup_project(&files, "src/**", MARKUP);
    let unsafe_library = LIBRARY.replace("'<b>x</b>';", "location.hash;");
    undone_and_redone(&warm, ("src/lib.ts", LIBRARY, &unsafe_library), ("src/alone.ts", "export const alone = 2;\n"));
}

const JS_LIBRARY: &str = "export const TITLE = '<b>x</b>';\n";
const JS_PROJECT: [(&str, &str); 3] = [
    ("lib.js", JS_LIBRARY),
    ("page.js", "import { TITLE } from './lib.js';\n\nexport function show(el) {\n  el.innerHTML = TITLE;\n}\n"),
    ("alone.js", "export const alone = 1;\n"),
];

#[test]
fn a_unit_whose_edit_starts_or_stops_reading_trees_is_cached_accordingly() {
    let writes = "import { TITLE } from './lib';\n\nexport function other(el: HTMLElement) {\n  el.innerHTML = TITLE;\n}\n";
    let files = [PROJECT.as_slice(), &[("src/lib.ts", LIBRARY)]].concat();
    let warm = markup_project(&files, "src/**", MARKUP);
    step(&warm, "alone starts to read", &[("src/alone.ts", writes)], 1);
    step(&warm, "page stops reading", &[("src/page.ts", "export const page = 1;\n")], 1);
    let unsafe_library = LIBRARY.replace("'<b>x</b>';", "location.hash;");
    let found = step(&warm, "the constant changes", &[("src/lib.ts", &unsafe_library)], 2);
    assert!(found.iter().any(|finding| finding.contains("alone.ts")) && !found.iter().any(|finding| finding.contains("page.ts")), "{found:?}");
    step(&warm, "alone stops reading", &[("src/alone.ts", "export const alone = 3;\n")], 1);
    let other_library = LIBRARY.replace("'<b>x</b>';", "location.search;");
    step(&warm, "no unit reads the constant", &[("src/lib.ts", &other_library)], 1);
}

/// #1415: a method declared with `this: void` reads no receiver, so reading it unbound is not
/// reported; an edit of the declaration in another file is read by the warm run.
#[test]
fn typescript_void_receiver_of_another_file_is_part_of_the_cache_key() {
    let library = "export class Panel {\n  close(this: void): void {}\n  open(): void {}\n  either(this: Panel | void): void {}\n  made(this: (value: number) => void): void {}\n}\n";
    let main = "import { Panel } from './library';\n\nexport function wire(panel: Panel) {\n  const close = panel.close;\n  const open = panel.open;\n  const either = panel.either;\n  const made = panel.made;\n  return [close, open, either, made];\n}\n";
    let files = [("src/library.ts", library), ("src/main.ts", main)];
    let warm = Project::new(&files);
    for (path, text) in &configuration("src/**/*.ts", "typescript.unbound-method") {
        warm.write(path, text);
    }
    let (base, _) = warm.check();
    assert_eq!(base.len(), 3, "only `this: void` reads no receiver: {base:?}");
    for (text, count) in [(library.replace("this: void)", ")"), 4), (library.to_owned(), 3)] {
        warm.write("src/library.ts", &text);
        let (found, _) = warm.check();
        assert_eq!(found, warm.cold().check().0, "warm and cold differ");
        assert_eq!(found.len(), count, "{found:?}");
    }
}

/// #1415: a `toString` property is one only when it may hold a function.
#[test]
fn typescript_a_to_string_property_counts_only_when_it_may_be_a_function() {
    let main = "declare const arrow: { toString: () => string };\ndeclare const text: { toString: string };\ndeclare const either: { toString: number | undefined };\nclass Named {\n  toString = 'name';\n}\nexport const shown = [`${arrow}`, `${text}`, `${either}`, `${new Named()}`];\n";
    let project = Project::new(&[("src/main.ts", main)]);
    for (path, text) in &configuration("src/**/*.ts", "typescript.no-base-to-string") {
        project.write(path, text);
    }
    let (found, _) = project.check();
    assert_eq!(found.len(), 3, "all but the function: {found:?}");
}
