//! The facts the native resolver reads from declaration files and export forms, as the Java
//! `NativeNodeDeclarationFactsTest` and `NativeNodeExportFactsTest` check them.

use super::scenarios::{UNIT, project, span, type_of};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::TypeFacts;
use ward_analysis_api::domain::types::FactKind;

const NUMBER: &str = "number";

#[test]
fn call_of_a_function_from_a_package_has_its_declared_return_type() {
    let unit = "import { load } from \"pkg\";\nconst r = load(1);\n";
    let p = project(unit)
        .file("node_modules/pkg/package.json", "{\"name\":\"pkg\",\"types\":\"./dist/index.d.ts\"}")
        .file("node_modules/pkg/dist/index.d.ts", "export declare function load(id: number): Promise<string>;\n");

    assert_eq!(type_of(&p, "load(1)"), "Promise<string>");
    let facts = p.answer(UNIT, &["load(1)"]);
    let target = facts.call_target(&span(unit, "load(1)")).unwrap();
    assert_eq!(target.name, "load");
    assert_eq!(target.parameters.iter().map(|ty| ty.display()).collect::<Vec<_>>(), ["number"]);
    assert_eq!(target.return_type.as_ref().unwrap().display(), "Promise<string>");
}

#[test]
fn finds_package_types_by_typings_main_and_at_types() {
    let unit = "import a from \"one\";\nimport b from \"two\";\nimport c from \"three\";\nconst x = a();\nconst y = b();\nconst z = c();\n";
    let p = project(unit)
        .file("node_modules/one/package.json", "{\"typings\":\"t.d.ts\"}")
        .file("node_modules/one/t.d.ts", "declare function f(): number;\nexport default f;\n")
        .file("node_modules/two/package.json", "{\"main\":\"./lib/main.js\"}")
        .file("node_modules/two/lib/main.d.ts", "declare function f(): string;\nexport default f;\n")
        .file("node_modules/@types/three/index.d.ts", "declare function f(): boolean;\nexport default f;\n");

    assert_eq!(type_of(&p, "a()"), NUMBER);
    assert_eq!(type_of(&p, "b()"), "string");
    assert_eq!(type_of(&p, "c()"), "boolean");
}

#[test]
fn reads_declarations_from_project_files_across_imports_and_re_exports() {
    let unit = "import { total, Box } from \"./lib\";\nconst copy = total;\nconst b = new Box().size;\n";
    let p = project(unit)
        .file("src/lib.ts", "export * from \"./inner\";\n")
        .file("src/inner.ts", "export const total: number = 3;\nexport class Box { size: number = 1; }\n");

    assert_eq!(type_of(&p, "total"), NUMBER);
    assert_eq!(type_of(&p, "new Box().size"), NUMBER);
}

#[test]
fn merges_interfaces_and_reads_ambient_globals() {
    let p = project("const a = shared.one;\nconst b = shared.two;\nconst c = flag;\n")
        .file("types/a.d.ts", "interface Shared { one: string }\ndeclare const shared: Shared;\n")
        .file("types/b.d.ts", "interface Shared { two: number }\ndeclare var flag: boolean;\n");

    assert_eq!(type_of(&p, "shared.one"), "string");
    assert_eq!(type_of(&p, "shared.two"), NUMBER);
    assert_eq!(type_of(&p, "flag"), "boolean");
}

#[test]
fn reads_ambient_modules_namespaces_and_global_augmentations() {
    let p = project("import { read } from \"fake\";\nconst a = read();\nconst b = Util.size;\nconst c = augmented;\n")
        .file("types/env.d.ts", "declare module \"fake\" { export function read(): string; }\ndeclare namespace Util { const size: number; }\n")
        .file("types/mod.d.ts", "export {};\ndeclare global { var augmented: bigint; }\n");

    assert_eq!(type_of(&p, "read()"), "string");
    assert_eq!(type_of(&p, "Util.size"), NUMBER);
    assert_eq!(type_of(&p, "augmented"), "bigint");
}

#[test]
fn reads_aliases_unions_literals_and_generics_at_declaration_level() {
    let unit = "import { pick, Mode, Pair, Opts } from \"./types\";\nconst a = pick(\"x\");\nconst mode: Mode = null as any;\nconst copy = mode;\nconst d: Pair<string> = null as any;\nconst e = d.first;\nconst o: Opts = null as any;\nconst depth = o.depth;\n";
    let p = project(unit).file(
        "src/types.d.ts",
        "export type Mode = \"fast\" | \"slow\";\nexport type Opts = { depth: number } & { name?: string };\nexport interface Pair<T> { first: T; second: T[] }\nexport declare function pick<K extends string>(key: K): Pair<K>;\n",
    );

    assert_eq!(type_of(&p, "pick(\"x\")"), "Pair<string>");
    assert_eq!(type_of(&p, "mode"), "\"fast\" | \"slow\"");
    assert_eq!(type_of(&p, "d.first"), "string");
    assert_eq!(type_of(&p, "o.depth"), NUMBER);
}

#[test]
fn a_type_that_no_declaration_names_is_unknown_and_an_alias_of_numbers_reads_as_them() {
    let unit = "type Family = 4 | 6;\nconst error = new Error(\"x\") as NodeJS.ErrnoException;\nconst gone = new Error(\"x\") as Missing;\nconst family: Family = 4;\nconst copy = family;\n";
    let p = project(unit);

    assert_eq!(type_of(&p, "error"), "-");
    assert_eq!(type_of(&p, "gone"), "-");
    assert_eq!(type_of(&p, "family"), "4 | 6");
}

#[test]
fn keeps_package_indexes_between_runs_by_content_hash() {
    let p = project("import { load } from \"pkg\";\nconst r = load(1);\n")
        .file("node_modules/pkg/package.json", "{\"types\":\"index.d.ts\"}")
        .file("node_modules/pkg/index.d.ts", "export declare function load(id: number): Promise<string>;\n");

    let first = type_of(&p, "load(1)");
    let stored = p.cache_entries();
    let reads_before = p.reads();
    let second = type_of(&p, "load(1)");

    assert_eq!(first, "Promise<string>");
    assert_eq!(second, first);
    assert!(stored > 0 && p.cache_hits() > 0);
    assert_eq!(p.cache_entries(), stored);
    assert!(p.reads() - reads_before < reads_before);
}

#[test]
fn a_module_is_looked_for_once_however_many_names_come_through_it() {
    let calls: Vec<String> = (0..20).map(|at| format!("load{at}(1)")).collect();
    let names = |write: fn(usize) -> String| (0..20).map(write).collect::<String>();
    let unit = format!("import {{ {}}} from \"pkg\";\n{}", names(|at| format!("load{at}, ")), names(|at| format!("load{at}(1);\n")));
    let p = project(&unit)
        .file("node_modules/pkg/index.d.ts", "export * from \"missing\";\nexport * from \"./parts\";\n")
        .file("node_modules/pkg/parts.d.ts", &names(|at| format!("export declare function load{at}(id: number): string;\n")));

    let before = p.lookups();
    p.answer(UNIT, &[&calls[0]]);
    let one = p.lookups() - before;
    let all = p.answer(UNIT, &calls.iter().map(String::as_str).collect::<Vec<_>>());

    assert_eq!(all.type_of(&span(&unit, &calls[19])).map(|ty| ty.display()).as_deref(), Some("string"));
    assert_eq!(p.lookups() - before - one, one);
}

/// Declarations of the standard library of Node write a module under one of its two names and
/// export it again under the other, in either direction.
#[test]
fn a_built_in_module_declared_under_one_name_and_exported_under_the_other_resolves() {
    let unit = "import { a } from \"node:one\";\nimport { b } from \"one\";\nimport { c } from \"node:two\";\nimport { d } from \"two\";\nimport { e } from \"node:three\";\nimport { f } from \"four\";\nconst r1 = a();\nconst r2 = b();\nconst r3 = c();\nconst r4 = d();\nconst r5 = e();\nconst r6 = f();\n";
    let p = project(unit).file(
        "types/env.d.ts",
        "declare module \"node:one\" { export function a(): string; export function b(): number; }\ndeclare module \"one\" { export * from \"node:one\"; }\ndeclare module \"two\" { export function c(): boolean; export function d(): bigint; }\ndeclare module \"node:two\" { export * from \"two\"; }\ndeclare module \"three\" { export function e(): symbol; }\ndeclare module \"node:four\" { export function f(): string; }\n",
    );

    assert_eq!(type_of(&p, "a()"), "string");
    assert_eq!(type_of(&p, "b()"), NUMBER);
    assert_eq!(type_of(&p, "c()"), "boolean");
    assert_eq!(type_of(&p, "d()"), "bigint");
    assert_eq!(type_of(&p, "e()"), "symbol");
    // Nothing declares `four`, which may be a package of that name.
    assert_eq!(type_of(&p, "f()"), "-");
}

const EXPORTS: &str = "import dflt from \"a\";
import assigned from \"b\";
import { ns, wide } from \"c\";
import { q } from \"ambient\";
import { K } from \"./k\";
const r1 = dflt();
const r2 = assigned();
const r3 = ns.g();
const r4 = wide;
const r5 = q;
const r6 = new K();
";

fn exports() -> super::scenarios::TypeProject {
    project(EXPORTS)
        .file("node_modules/a/package.json", "{\"types\":\"index.d.ts\"}")
        .file("node_modules/a/index.d.ts", "export default function dflt(): number;\n")
        .file("node_modules/b/package.json", "{\"types\":\"index.d.ts\"}")
        .file("node_modules/b/index.d.ts", "declare function f(): string;\nexport = f;\n")
        .file("node_modules/c/package.json", "{\"types\":\"index.d.ts\"}")
        .file("node_modules/c/index.d.ts", "export * as ns from \"./inner\";\nexport { v as wide } from \"./inner\";\n")
        .file("node_modules/c/inner.d.ts", "export declare const v: boolean;\nexport declare function g(): number;\n")
        .file("types/amb.d.ts", "declare module \"ambient\" { export const q: string; }\n")
        .file("src/k.js", "export class K { m(x) { return x; } static s() { return 1; } }\n")
}

#[test]
fn default_assigned_and_re_exported_names_resolve() {
    let p = exports();
    assert_eq!(type_of(&p, "dflt()"), NUMBER);
    assert_eq!(type_of(&p, "assigned()"), "string");
    assert_eq!(type_of(&p, "ns.g()"), NUMBER);
    assert_eq!(type_of(&p, "wide"), "boolean");
}

#[test]
fn ambient_modules_and_java_script_classes_resolve() {
    let p = exports();
    assert_eq!(type_of(&p, "q"), "string");
    assert_eq!(type_of(&p, "new K()"), "K");
}

/// A name that another thread is resolving is not a cycle, so units answered at the same time get the
/// types they get alone.
#[test]
fn units_answered_at_the_same_time_get_the_types_they_get_alone() {
    let unit = "import { load } from \"./index\";\nconst r = load(1);\n";
    let mut p = project(unit).file("src/index.ts", "export * from \"./part0\";\n");
    for at in 0..40 {
        p = p.file(&format!("src/part{at}.ts"), &format!("export * from \"./part{}\";\n", at + 1));
    }
    let p = p.file("src/part40.ts", "export * from \"./index\";\nexport declare function load(id: number): string;\n");
    assert_eq!(type_of(&p, "load(1)"), "string");
    let facts = p.facts();
    let place = span(unit, "load(1)");
    let read = || {
        let source = SourceUnit::new(UNIT, AnalysisLanguage::TypeScript, unit).unwrap();
        facts.facts_of(&source, std::slice::from_ref(&place), &[FactKind::Type].into()).type_of(&place).map(|ty| ty.display())
    };
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..8).map(|_| scope.spawn(|| (0..50).filter(|_| read().as_deref() != Some("string")).count())).collect();
        let wrong: usize = workers.into_iter().map(|worker| worker.join().unwrap()).sum();
        assert_eq!(wrong, 0, "answers that differ from the type read alone");
    });
}
