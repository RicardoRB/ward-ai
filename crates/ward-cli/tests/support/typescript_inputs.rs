//! #1341, #1399: what the type facts of a TypeScript unit read of other files is part of its cache
//! key, also of files that no import of it shows and through an import that comes to name another.

use super::{Project, configuration};

/// #1341, #1309: the typed rules of a file read a return type, a type alias and a type predicate
/// that another file declares, so an edit of that file is part of the cache key.
#[test]
fn typescript_types_declared_in_another_file_are_part_of_the_cache_key() {
    let guards = "export interface Stream { on(name: string): void }\nexport type Bytes = Uint8Array;\nexport function makeBytes(): Bytes { return new Uint8Array(1); }\nexport function isStream(value: unknown): value is Stream { return typeof value === 'object'; }\n";
    let changed = guards.replace("type Bytes = Uint8Array", "type Bytes = number[]").replace("value is Stream {", "boolean {");
    assert_ne!(changed, guards);
    let main = "import { isStream, makeBytes, type Stream } from './guards.js';\n\nexport function destroy(body: unknown): void {\n  makeBytes().sort();\n  if (isStream(body)) {\n    (body as Stream & { destroy(): void }).destroy();\n  }\n}\n\nexport function raw(body: unknown): string {\n  return body as string;\n}\n";
    let library = "interface Uint8Array { sort(): this }\ninterface Array<T> { sort(): this; length: number; [n: number]: T }\n";
    let files = [("package.json", "{\n  \"name\": \"shop\",\n  \"type\": \"module\"\n}\n"), ("node_modules/typescript/lib/lib.esnext.full.d.ts", library), ("src/main.ts", main), ("src/guards.ts", guards)];
    for rules in ["typescript.no-unsafe-type-assertion", "typescript.no-unsafe-type-assertion\", \"typescript.require-array-sort-compare"] {
        let warm = Project::new(&files);
        for (path, text) in &configuration("src/**/*.ts", rules) {
            warm.write(path, text);
        }
        let (base, _) = warm.check();
        assert_eq!(base.len(), 2, "the assertion after the predicate and the one of an unknown value: {base:?}");
        for text in [changed.as_str(), guards] {
            warm.write("src/guards.ts", text);
            let (found, _) = warm.check();
            assert_eq!(found, warm.cold().check().0, "{rules}: warm and cold differ");
            assert_eq!(found == base, text == guards, "{rules}: {found:?}");
        }
    }
}

/// A library in the place of TypeScript's: `sort` of a byte array returns itself, so only the
/// `sort` of a `number[]` without a comparer is reported.
const SORT_LIBRARY: (&str, &str) = ("node_modules/typescript/lib/lib.esnext.full.d.ts", "interface Uint8Array { sort(): this }\ninterface Array<T> { sort(): this; length: number; [n: number]: T }\n");

/// Edits `files` to `edits` and back, under `rule` with the files that match `excluded` left out of
/// the units: warm and cold runs agree, and each edit changes the findings.
fn typescript_edit_is_part_of_the_key(excluded: Option<&str>, rule: &str, files: &[(&str, &str)], edits: &[(&str, &str)]) {
    let warm = Project::new(files);
    for (path, text) in &configuration("**/*.ts", rule) {
        let exclusion = excluded.filter(|_| path == "ward-rules.toml").map(|glob| format!("\n[exclude]\npaths = [\"{glob}\"]\n"));
        warm.write(path, &format!("{text}{}", exclusion.unwrap_or_default()));
    }
    let (base, _) = warm.check();
    let original: Vec<(&str, &str)> = files.iter().copied().filter(|(path, _)| edits.iter().any(|(edited, _)| edited == path)).collect();
    for (step, texts) in [("edited", edits), ("back", &original)] {
        texts.iter().for_each(|(path, text)| warm.write(path, text));
        let (found, _) = warm.check();
        assert_eq!(found, warm.cold().check().0, "{rule}, {excluded:?}, {step}: warm and cold differ");
        assert_eq!(found == base, step == "back", "{rule}, {excluded:?}, {step}: {found:?}");
    }
}

/// #1399: a `.d.ts` of the project declares globals for files that import nothing of it, whether
/// or not it is a unit itself.
#[test]
fn typescript_global_declaration_that_no_file_imports_is_part_of_the_cache_key() {
    let bytes = "declare function load(): Uint8Array;\n";
    let files = [SORT_LIBRARY, ("types/globals.d.ts", bytes), ("src/use.ts", "load().sort();\n")];
    for excluded in [None, Some("types/**")] {
        typescript_edit_is_part_of_the_key(excluded, "typescript.require-array-sort-compare", &files, &[("types/globals.d.ts", "declare function load(): number[];\n")]);
    }
}

/// #1399: a `/// <reference path>` of a `.d.ts` makes a script declare globals too.
#[test]
fn typescript_global_declaration_of_a_referenced_script_is_part_of_the_cache_key() {
    let files = [SORT_LIBRARY, ("types/globals.d.ts", "/// <reference path=\"../src/helper.ts\" />\n"), ("src/helper.ts", "declare function load(): Uint8Array;\n"), ("src/use.ts", "load().sort();\n")];
    typescript_edit_is_part_of_the_key(None, "typescript.require-array-sort-compare", &files, &[("src/helper.ts", "declare function load(): number[];\n")]);
}

/// #1399: an install changes the declarations and the version of a package.
#[test]
fn typescript_types_of_an_installed_package_are_part_of_the_cache_key() {
    let manifest = "{\"name\": \"dep\", \"version\": \"1.0.0\", \"types\": \"index.d.ts\"}";
    let files = [
        SORT_LIBRARY,
        ("package.json", "{\"name\": \"shop\", \"dependencies\": {\"dep\": \"1.0.0\"}}"),
        ("node_modules/dep/package.json", manifest),
        ("node_modules/dep/index.d.ts", "export declare function load(): Uint8Array;\n"),
        ("src/use.ts", "import { load } from 'dep';\n\nload().sort();\n"),
    ];
    let updated = manifest.replace("1.0.0\"", "1.0.1\"");
    let edits = [("node_modules/dep/index.d.ts", "export declare function load(): number[];\n"), ("node_modules/dep/package.json", updated.as_str())];
    typescript_edit_is_part_of_the_key(None, "typescript.require-array-sort-compare", &files, &edits);
}

/// #1399: `paths` that swap two files leave the files a unit reaches, and their texts, as they
/// were: only the file each import names changes.
#[test]
fn typescript_file_that_an_import_names_is_part_of_the_cache_key() {
    let config = |one: &str, two: &str| format!("{{\"compilerOptions\": {{\"baseUrl\": \".\", \"paths\": {{\"@a\": [\"{one}\"], \"@b\": [\"{two}\"]}}}}}}");
    let (base, swapped) = (config("src/one.ts", "src/two.ts"), config("src/two.ts", "src/one.ts"));
    let imports = "import { load } from '@a';\nimport { load as other } from '@b';\n\nload().sort();\nother();\n";
    let files = [
        SORT_LIBRARY,
        ("tsconfig.json", base.as_str()),
        ("src/one.ts", "export function load(): Uint8Array { return new Uint8Array(1); }\n"),
        ("src/two.ts", "export function load(): number[] { return []; }\n"),
    ];
    let through = [("src/use.ts", imports)];
    let again = [("src/use.ts", "import './middle';\n"), ("src/middle.ts", imports)];
    for importers in [through.as_slice(), again.as_slice()] {
        let files = [files.as_slice(), importers].concat();
        typescript_edit_is_part_of_the_key(None, "typescript.require-array-sort-compare", &files, &[("tsconfig.json", swapped.as_str())]);
    }
}

/// #1399: `noUncheckedIndexedAccess` makes an element read by index possibly `undefined`.
#[test]
fn typescript_index_option_of_the_config_is_part_of_the_cache_key() {
    let config = |on: bool| format!("{{\"compilerOptions\": {{\"strict\": true, \"noUncheckedIndexedAccess\": {on}}}}}");
    let (off, on) = (config(false), config(true));
    let files = [("tsconfig.json", off.as_str()), ("src/use.ts", "export function first(list: string[]): string {\n  return list[0] as string;\n}\n")];
    typescript_edit_is_part_of_the_key(None, "typescript.non-nullable-type-assertion-style", &files, &[("tsconfig.json", on.as_str())]);
}

/// #1412: with `strictBindCallApply` off, `bind` gives `any`, so what it gives is reported when it
/// is called. The option is set by the config itself or by a base it extends.
#[test]
fn typescript_bind_option_of_the_config_is_part_of_the_cache_key() {
    let library = ("node_modules/typescript/lib/lib.esnext.full.d.ts", "interface Function { bind(this: Function, receiver: any): any; }\n");
    let code = ("src/use.ts", "declare function add(a: number): number;\nconst bound = add.bind(null);\nbound(1);\n");
    let config = |on: bool| format!("{{\"compilerOptions\": {{\"strictBindCallApply\": {on}}}}}");
    let (off, on) = (config(false), config(true));
    let extending = "{\"extends\": \"./config/base.json\"}";
    for (from, to) in [(off.as_str(), on.as_str()), (on.as_str(), off.as_str())] {
        let own = [library, code, ("tsconfig.json", from)];
        typescript_edit_is_part_of_the_key(None, "typescript.no-unsafe-call", &own, &[("tsconfig.json", to)]);
        let inherited = [library, code, ("tsconfig.json", extending), ("config/base.json", from)];
        typescript_edit_is_part_of_the_key(None, "typescript.no-unsafe-call", &inherited, &[("config/base.json", to)]);
    }
}
