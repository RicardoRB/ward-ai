//! #1399: the type facts read every file of the project that an import names, so a file that is no
//! unit, such as one that `[exclude] paths` leaves out, is part of the keys of the units that reach it.

use super::{Project, configuration};
use crate::ward_run::{parse_report, run_check_with};

/// A library in the place of TypeScript's: `sort` of a byte array returns itself, so only the
/// `sort` of a `number[]` without a comparer is reported.
const LIBRARY: (&str, &str) = ("node_modules/typescript/lib/lib.esnext.full.d.ts", "interface Uint8Array { sort(): this }\ninterface Array<T> { sort(): this; length: number; [n: number]: T }\n");
const BYTES: &str = "export function load(): Uint8Array { return new Uint8Array(1); }\n";
const NUMBERS: &str = "export function load(): number[] { return []; }\n";
/// [`BYTES`] with another body and a comment, which changes no declaration.
const SAME_DECLARATIONS: &str = "// read at start\nexport function load(): Uint8Array { const size = 2; return new Uint8Array(size); }\n";
const USE: &str = "import { load } from './middle';\n\nload().sort();\n";
/// A unit that reaches nothing outside the units, so no edit here analyses it again.
const APART: (&str, &str) = ("src/apart.ts", "export function apart(): number[] { return []; }\napart().sort();\n");

/// A project whose files that match `lib/**` are left out of the units, under the typed sort rules.
fn project(files: &[(&str, &str)]) -> Project {
    let project = Project::new(&[LIBRARY, APART]);
    for (path, text) in files {
        project.write(path, text);
    }
    for (path, text) in &configuration("**/*.{ts,js}", "typescript.require-array-sort-compare\", \"javascript.require-array-sort-compare") {
        let exclusion = if path == "ward-rules.toml" { "\n[exclude]\npaths = [\"lib/**\"]\n" } else { "" };
        project.write(path, &format!("{text}{exclusion}"));
    }
    project
}

/// Checks warm and cold, which agree, and gives the findings and the files the warm run analysed.
fn check(warm: &Project, step: &str) -> (Vec<String>, usize) {
    let (found, analysed) = warm.check();
    assert_eq!(found, warm.cold().check().0, "{step}: warm and cold differ");
    (found, analysed)
}

/// Edits `edited`, which holds [`BYTES`] with what `files` put around it: another body, another
/// return type, removed, added again, and as it was. `reaching` units reach it.
fn follows(name: &str, files: &[(&str, &str)], edited: &str, reaching: usize) {
    let itself = usize::from(edited.starts_with("src/"));
    let warm = project(files);
    warm.write(edited, BYTES);
    let (base, _) = check(&warm, name);
    assert_eq!(base.len(), 1, "{name}: only the sort of the unit apart: {base:?}");
    assert_eq!(check(&warm, name), (base.clone(), 0), "{name}: nothing changed");
    warm.write(edited, SAME_DECLARATIONS);
    assert_eq!(check(&warm, name), (base.clone(), itself), "{name}: no declaration changed");
    warm.write(edited, NUMBERS);
    let (changed, analysed) = check(&warm, name);
    assert!(changed.len() > base.len(), "{name}: the type changed: {changed:?}");
    assert_eq!(analysed, reaching, "{name}");
    // a call whose type is unknown is not reported, so the finding goes with the file
    std::fs::remove_file(warm.0.join(edited)).expect("remove");
    assert_eq!(check(&warm, name).0, base, "{name}: removed");
    warm.write(edited, NUMBERS);
    assert_eq!(check(&warm, name).0, changed, "{name}: restored");
    warm.write(edited, BYTES);
    assert_eq!(check(&warm, name).0, base, "{name}: back");
}

#[test]
fn typescript_excluded_file_that_a_unit_imports_is_part_of_the_cache_key() {
    follows("imported", &[("src/middle.ts", "export { load } from '../lib/load';\n"), ("src/use.ts", USE)], "lib/load.ts", 2);
    follows("direct", &[("src/use.ts", "import { load } from '../lib/load';\n\nload().sort();\n")], "lib/load.ts", 1);
}

#[test]
fn typescript_file_reached_through_an_excluded_file_is_part_of_the_cache_key() {
    let files = [("src/middle.ts", "export * from '../lib/barrel';\n"), ("src/use.ts", USE), ("lib/barrel.ts", "export * from './load';\n")];
    follows("through an excluded file", &files, "lib/load.ts", 2);
    // A unit that only an excluded file imports is in the closure of no unit.
    let files = [("src/middle.ts", "export * from '../lib/barrel';\n"), ("src/use.ts", USE), ("lib/barrel.ts", "export * from '../src/deep/load';\n")];
    follows("back into the units", &files, "src/deep/load.ts", 3);
}

#[test]
fn typescript_excluded_file_behind_an_alias_is_part_of_the_cache_key() {
    let config = "{\"compilerOptions\": {\"baseUrl\": \".\", \"paths\": {\"@lib/*\": [\"lib/*\"]}}}";
    follows("alias", &[("tsconfig.json", config), ("src/use.ts", "import { load } from '@lib/load';\n\nload().sort();\n")], "lib/load.ts", 1);
}

#[test]
fn javascript_that_imports_an_excluded_file_is_keyed_on_it() {
    follows("javascript", &[("src/use.js", "import { load } from '../lib/load';\n\nload().sort();\n")], "lib/load.ts", 1);
}

/// Files that are no units for other reasons than `[exclude] paths` are followed the same way.
#[test]
fn typescript_file_reached_through_a_file_that_is_no_unit_is_part_of_the_cache_key() {
    let barrel = "export * from './load';\n";
    let large = format!("{barrel}// {}\n", "x".repeat(1_100_000));
    for (name, file, text) in [("over the size limit", "src/barrel.ts", large.as_str()), ("minified", "src/barrel.min.ts", barrel), ("in a build folder", "dist/barrel.ts", barrel), ("gitignored", "gen/barrel.ts", barrel)] {
        let through = if file.starts_with("src/") { text.to_owned() } else { text.replace("./load", "../src/load") };
        let import = format!("import {{ load }} from '../{}';\n\nload().sort();\n", file.trim_end_matches(".ts"));
        let warm = project(&[(file, &through), ("src/use.ts", &import), ("src/load.ts", BYTES), (".gitignore", "gen/\n")]);
        let (base, _) = warm.check();
        for (step, text) in [("edited", NUMBERS), ("back", BYTES)] {
            warm.write("src/load.ts", text);
            let (found, _) = check(&warm, name);
            assert_eq!(found == base, step == "back", "{name}, {step}: {found:?}");
        }
    }
}

/// An excluded file that does not parse gives the facts nothing to read until it is repaired.
#[test]
fn typescript_excluded_file_that_does_not_parse_is_read_again_once_it_does() {
    let warm = project(&[("src/use.ts", "import { load } from '../lib/load';\n\nload().sort();\n")]);
    warm.write("lib/load.ts", "export function load(: number[] {\n");
    let (broken, _) = check(&warm, "broken");
    warm.write("lib/load.ts", NUMBERS);
    let (repaired, _) = check(&warm, "repaired");
    assert!(repaired.len() > broken.len(), "{repaired:?}");
}

/// Checks `src/use.ts` as the check after an edit does, and gives what it reports and whether it
/// analysed the file.
fn check_after_edit(project: &Project) -> (Vec<String>, bool) {
    let (stdout, stderr) = run_check_with(&project.0, &["--verbose"], &["--profile", "edit", "--path", "src/use.ts"]);
    let report = parse_report(&stdout.replace(project.0.to_str().expect("path"), "<ROOT>"), &stderr);
    let found = report["checks"][0]["findings"].as_array().unwrap_or_else(|| panic!("findings: {report}")).iter().map(ToString::to_string).collect();
    assert!(stderr.contains("event=edited-run units=1"), "{stderr}");
    (found, stderr.contains("event=edited-run units=1 analyzed=1"))
}

/// The check after an edit follows only what the edited units reach, and keys them as a full
/// check does, so each takes from the cache what the other analysed.
#[test]
fn typescript_check_after_an_edit_and_full_check_share_outcomes_through_excluded_files() {
    let direct = [("src/use.ts", "import { load } from '../lib/load';\n\nload().sort();\n")];
    let through = [("src/middle.ts", "export * from '../lib/barrel';\n"), ("src/use.ts", USE), ("lib/barrel.ts", "export * from './load';\n")];
    for (name, files, others) in [("direct", &direct[..], 0), ("through", &through[..], 1)] {
        let warm = project(files);
        let [(manifest, text), _] = configuration("**/*.ts", "typescript.require-array-sort-compare");
        warm.write(&manifest, &text.replace("[\"default\"]", "[\"default\", \"edit\"]"));
        warm.write("lib/load.ts", BYTES);
        let (base, _) = check(&warm, name);
        warm.write("lib/load.ts", NUMBERS);
        let (edited, analysed) = check_after_edit(&warm);
        assert!(analysed && !edited.is_empty(), "{name}: the excluded file changed: {edited:?}");
        let (full, analysed) = warm.check();
        assert_eq!(analysed, others, "{name}: the full check takes the edited unit from the cache");
        assert!(full.len() > base.len(), "{name}: {full:?}");
        warm.write("lib/load.ts", "export function load(): string[] { return []; }\n");
        let (full, analysed) = warm.check();
        assert_eq!(analysed, others + 1, "{name}");
        let (edited, analysed) = check_after_edit(&warm);
        assert!(!analysed, "{name}: the check after an edit takes the full check's outcome");
        assert!(edited.iter().all(|finding| full.contains(finding)), "{name}: {edited:?} {full:?}");
    }
}
