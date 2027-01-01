//! Each project rule of TypeScript that finds little on real code, on a small violating and a
//! passing project: a run that reads the stored summaries reports what a cold run reports, and an
//! edit of the input that decides a finding, often a manifest or another file, removes it and
//! brings it back.

use crate::edited_project::Project;

/// One rule: the files of the violating project, its findings as `file:line`, and the files whose
/// new text makes the project pass.
struct Case {
    rule: &'static str,
    violating: &'static [(&'static str, &'static str)],
    findings: &'static [&'static str],
    passing: &'static [(&'static str, &'static str)],
}

const CONFIGURATION: &str = "version = 2\n\n[checks.ward]\nuses = \"ward\"\nprofiles = [\"default\"]\n\n[checks.ward.paths]\nmatch = [\"**/*.{ts,tsx}\"]\n";
/// A file that no rule finds anything in; a comment above it makes the project stage run again.
const UNRELATED: &str = "export {};\n";

const NEXT: (&str, &str) = ("package.json", "{\"name\": \"app\", \"dependencies\": {\"next\": \"15\"}}\n");
const NOT_NEXT: (&str, &str) = ("package.json", "{\"name\": \"app\"}\n");
const WORKSPACE: &str = "packages:\n  - packages/*\ncatalog:\n  react: ^18\n  lodash: ^4\n";
const CATALOG_ONE: &str = "packages:\n  - packages/*\ncatalog:\n  react: ^18\n";

const EXPORTS: &str = "{\"name\": \"colors\", \"exports\": {\"./*\": \"./dist/*.js\"}}\n";
const BUILD: &str = "{\"compilerOptions\": {\"outDir\": \"dist\", \"rootDir\": \"src\"}}\n";
const KIT: (&str, &str) = ("node_modules/start-kit/package.json", "{\"name\": \"start-kit\", \"bin\": {\"start-kit-server\": \"x.js\"}}\n");
const KIT_USER: &str = "{\"name\": \"app\", \"devDependencies\": {\n  \"start-kit\": \"1\"\n}}\n";

const CASES: &[Case] = &[
    Case {
        rule: "no-undeclared-env-vars",
        violating: &[("turbo.json", "{\"globalEnv\": [\"API_URL\"]}\n"), ("src/env.ts", "export const url = process.env.API_URL;\nexport const key = process.env.SECRET_KEY;\n")],
        findings: &["src/env.ts:2"],
        passing: &[("turbo.json", "{\"globalEnv\": [\"API_URL\", \"SECRET_KEY\"]}\n")],
    },
    Case {
        rule: "knip-binaries",
        violating: &[("node_modules/eslint/package.json", "{\"name\": \"eslint\", \"bin\": {\"eslint\": \"x.js\"}}\n"), ("package.json", "{\"name\": \"app\", \"scripts\": {\n  \"lint\": \"eslint .\"\n}}\n")],
        findings: &["package.json:2"],
        passing: &[("package.json", "{\"name\": \"app\", \"scripts\": {\n  \"lint\": \"eslint .\"\n}, \"devDependencies\": {\"eslint\": \"9\"}}\n")],
    },
    Case {
        rule: "knip-catalog",
        violating: &[("pnpm-workspace.yaml", WORKSPACE), ("package.json", "{\"name\": \"app\", \"dependencies\": {\"react\": \"catalog:\"}}\n")],
        findings: &["pnpm-workspace.yaml:5"],
        passing: &[("package.json", "{\"name\": \"app\", \"dependencies\": {\"react\": \"catalog:\", \"lodash\": \"catalog:\"}}\n")],
    },
    Case {
        rule: "knip-catalog-references",
        violating: &[("pnpm-workspace.yaml", CATALOG_ONE), ("package.json", "{\"name\": \"app\", \"dependencies\": {\n  \"react\": \"catalog:\",\n  \"lodash\": \"catalog:\"\n}}\n")],
        findings: &["package.json:3"],
        passing: &[("pnpm-workspace.yaml", WORKSPACE)],
    },
    Case {
        rule: "no-unresolved-imports",
        violating: &[("src/lib.ts", "export const present = 1;\n"), ("src/index.ts", "import { present, missing } from \"./lib\";\nexport const all = [present, missing];\n")],
        findings: &["src/index.ts:1"],
        passing: &[("src/lib.ts", "export const present = 1;\nexport const missing = 2;\n")],
    },
    Case {
        rule: "no-private-imports",
        violating: &[("src/sub/helpers.ts", "/** @private */\nexport const hidden = 1;\n"), ("src/index.ts", "import { hidden } from \"./sub/helpers\";\nexport const all = [hidden];\n")],
        findings: &["src/index.ts:1"],
        passing: &[("src/sub/helpers.ts", "/** @public */\nexport const hidden = 1;\n")],
    },
    Case {
        rule: "no-deprecated-imports",
        violating: &[("src/lib.ts", "/** @deprecated */\nexport const old = 1;\n"), ("src/index.ts", "import { old } from \"./lib\";\nexport const all = [old];\n")],
        findings: &["src/index.ts:1"],
        passing: &[("src/lib.ts", "export const old = 1;\n")],
    },
    Case {
        rule: "knip-ns-exports",
        violating: &[("src/lib.ts", "export const used = 1;\nexport const unused = 2;\n"), ("src/index.ts", "import * as lib from \"./lib\";\nexport const all = [lib.used];\n")],
        findings: &["src/lib.ts:2"],
        passing: &[("src/index.ts", "import * as lib from \"./lib\";\nexport const all = [lib.used, lib.unused];\n")],
    },
    Case {
        rule: "knip-ns-types",
        violating: &[("src/lib.ts", "export type Used = string;\nexport type Unused = number;\n"), ("src/index.ts", "import * as lib from \"./lib\";\nexport const first: lib.Used = \"\";\n")],
        findings: &["src/lib.ts:2"],
        passing: &[("src/index.ts", "import * as lib from \"./lib\";\nexport const first: lib.Used = \"\";\nexport const second: lib.Unused = 1;\n")],
    },
    Case {
        rule: "knip-namespace-members",
        violating: &[("src/lib.ts", "export namespace Util {\n  export const a = 1;\n  export const b = 2;\n}\n"), ("src/index.ts", "import { Util } from \"./lib\";\nexport const u = Util.a;\n")],
        findings: &["src/lib.ts:3"],
        passing: &[("src/index.ts", "import { Util } from \"./lib\";\nexport const u = [Util.a, Util.b];\n")],
    },
    Case {
        rule: "knip-enum-members",
        violating: &[("package.json", EXPORTS), ("tsconfig.json", "{}"), ("src/color.ts", "export enum Color {\n  Red,\n}\n")],
        findings: &["src/color.ts:2"],
        passing: &[("tsconfig.json", BUILD)],
    },
    Case {
        rule: "knip-enum-members",
        violating: &[("src/color.ts", "export enum Color {\n  Red,\n}\n"), ("src/barrel.ts", "export { Color as Paint } from \"./color\";\n"), ("src/main.ts", "import { Paint } from \"./barrel\";\nexport const all = [Paint.Blue];\n")],
        findings: &["src/color.ts:2"],
        passing: &[("src/main.ts", "import { Paint } from \"./barrel\";\nexport const all = [Paint.Red];\n")],
    },
    Case {
        rule: "knip-dev-dependencies",
        violating: &[KIT, ("package.json", KIT_USER), ("src/serve.ts", "export const started = 1;\n")],
        findings: &["package.json:2"],
        passing: &[("src/serve.ts", "import { spawn } from \"node:child_process\";\nexport const started = spawn(\"start-kit-server\");\n")],
    },
    Case {
        rule: "no-img-element",
        violating: &[NEXT, ("app/page.tsx", "export function Page() {\n  return <img src=\"a\" />;\n}\n")],
        findings: &["app/page.tsx:2"],
        passing: &[NOT_NEXT],
    },
    Case {
        rule: "no-head-element",
        violating: &[NEXT, ("app/page.tsx", "export function Page() {\n  return <head />;\n}\n")],
        findings: &["app/page.tsx:2"],
        passing: &[NOT_NEXT],
    },
];

/// The `file:line` of each finding, sorted; each is of `rule`.
fn places(findings: &[String], rule: &str) -> Vec<String> {
    let mut places: Vec<String> = findings
        .iter()
        .map(|finding| {
            let finding: serde_json::Value = serde_json::from_str(finding).expect("finding");
            assert_eq!(finding["rule"], format!("ward:typescript/{rule}"), "{finding}");
            format!("{}:{}", finding["file"].as_str().unwrap_or_default(), finding["line"])
        })
        .collect();
    places.sort();
    places
}

/// How many files the project rule took from the stored summaries in the run that logged `log`.
fn cached(log: &str) -> usize {
    let event = log.lines().find(|line| line.contains("event=project-summaries "));
    let count = event.and_then(|line| line.split(" cached=").nth(1)?.split_whitespace().next()?.parse().ok());
    count.unwrap_or_else(|| panic!("the project rule did not run over summaries: {log}"))
}

/// Writes `files` and a new comment in the unrelated file, checks warm and cold, and expects
/// `findings` of a warm run that read stored summaries.
fn step(project: &Project, case: &Case, files: &[(&str, &str)], findings: &[&str], run: usize) {
    for (path, text) in files {
        project.write(path, text);
    }
    project.write("src/unrelated.ts", &format!("// run {run}\n{UNRELATED}"));
    let (found, _, log) = project.run();
    let (cold, _) = project.cold().check();
    let what = format!("{} run {run}", case.rule);
    assert_eq!(found, cold, "{what}: warm and cold differ");
    assert_eq!(places(&found, case.rule), findings, "{what}: {found:?}");
    assert!(cached(&log) > 0, "{what}: {log}");
}

fn check(case: &Case) {
    let rules = format!("version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"typescript.{}\"]\n", case.rule);
    let project = Project::new(&[("ward.toml", CONFIGURATION), ("ward-rules.toml", &rules), ("src/unrelated.ts", UNRELATED), ("src/kept.ts", UNRELATED)]);
    for (path, text) in case.violating {
        project.write(path, text);
    }
    let (first, _, _) = project.run();
    assert_eq!(places(&first, case.rule), case.findings, "{}: {first:?}", case.rule);
    step(&project, case, &[], case.findings, 1);
    step(&project, case, case.passing, &[], 2);
    let restored: Vec<(&str, &str)> = case.violating.iter().copied().filter(|(path, _)| case.passing.iter().any(|(changed, _)| changed == path)).collect();
    step(&project, case, &restored, case.findings, 3);
}

#[test]
fn a_rarely_found_project_rule_reads_the_stored_summaries_as_a_cold_run_reads_the_files() {
    CASES.iter().for_each(check);
}

/// Each manifest that a project rule newly reads, edited alone: the warm run is not served the
/// outcome of the text before.
#[test]
fn an_edit_of_a_tsconfig_a_lint_staged_command_or_an_installed_package_alone_is_part_of_the_cache_key() {
    let rules = "version = 1\n\n[select]\npreset = \"none\"\ninclude = [\"typescript.knip-enum-members\", \"typescript.knip-dev-dependencies\"]\n";
    let color = "export enum Color {\n  Red,\n}\n";
    let project = Project::new(&[("ward.toml", CONFIGURATION), ("ward-rules.toml", rules), ("package.json", EXPORTS), ("tsconfig.json", "{}"), ("src/color.ts", color)]);
    let agree = |count: usize| {
        let (found, _, _) = project.run();
        assert_eq!(found, project.cold().check().0, "warm and cold differ");
        assert_eq!(found.len(), count, "{found:?}");
    };
    agree(1);
    project.write("tsconfig.json", BUILD);
    agree(0);
    project.write("package.json", "{\"name\": \"colors\", \"exports\": \"./dist/color.js\", \"devDependencies\": {\"start-kit\": \"1\"}}\n");
    agree(1);
    project.write("package.json", "{\"name\": \"colors\", \"exports\": \"./dist/color.js\", \"lint-staged\": {\"*\": \"start-kit-server\"}, \"devDependencies\": {\"start-kit\": \"1\", \"lint-staged\": \"1\"}}\n");
    agree(1);
    project.write(KIT.0, KIT.1);
    agree(0);
}
