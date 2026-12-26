//! #1399: a TypeScript or JavaScript unit keys on what it reads of the files around it, not on
//! their text: warm and cold runs agree after each edit, and an edit analyses only the files that
//! read what it changed.

use super::{Edit, Project, configuration};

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
        library("body of a function no surface shows", "const text = 'a';", "const text = 'b';", [1, 5]),
        library("return type", "load(): Uint8Array { return new Uint8Array(1); }", "load(): number[] { return []; }", [6, 6]),
        library("constant written as markup", "'<b>x</b>';", "location.hash;", [1, 5]),
        library("later write of an object", "{ a: '<b>y</b>' };\n", "{ a: '<b>y</b>' };\nNAMES.a = location.hash;\n", [1, 5]),
        library("renamed export", "export function load", "export function fetchAll", [6, 6]),
        Change { name: "added file", edit: Edit::Write("src/extra.ts", "export const extra = 2;\n"), analysed: [8, 8] },
        Change { name: "removed file", edit: Edit::Remove("src/lib.ts"), analysed: [6, 6] },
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

/// The same in a project of JavaScript files only.
#[test]
fn javascript_units_are_analysed_again_only_for_what_they_read_of_an_edited_file() {
    let library = "export const TITLE = '<b>x</b>';\n";
    let files = [
        ("lib.js", library),
        ("page.js", "import { TITLE } from './lib.js';\n\nexport function show(el) {\n  el.innerHTML = TITLE;\n}\n"),
        ("alone.js", "export const alone = 1;\n"),
    ];
    let warm = Project::new(&files);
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
