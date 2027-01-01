//! The warm and cold runs of the TypeScript rules that read a `package.json` or a `tsconfig.json`,
//! after edits of those files.
use crate::configuration;
use crate::edited_project::Project;

/// Writes each edit and compares a warm run with a cold one; `expected` findings after each.
fn follows(project: &Project, edits: &[(&str, &str, usize)]) {
    for (step, (path, text, expected)) in edits.iter().enumerate() {
        project.write(path, text);
        let (found, _) = project.check();
        let (cold, _) = project.cold().check();
        assert_eq!(found, cold, "step {step}, {path}: warm and cold differ");
        assert_eq!(found.len(), *expected, "step {step}, {path}: {found:?}");
    }
}

fn configured(rule: &str, files: &[(&str, &str)]) -> Project {
    let project = Project::new(files);
    for (path, text) in &configuration("**/*.{ts,tsx}", rule) {
        project.write(path, text);
    }
    project
}

const VERBATIM: &str = "{\"compilerOptions\": {\"module\": \"nodenext\", \"verbatimModuleSyntax\": true}}\n";
const LOOSE: &str = "{\"compilerOptions\": {\"module\": \"nodenext\", \"verbatimModuleSyntax\": false}}\n";
const EXTENDING: &str = "{\"extends\": \"./tsconfig.base.json\", \"compilerOptions\": {\"module\": \"nodenext\"}}\n";
const COMMONJS_PACKAGE: &str = "{\"name\": \"app\"}\n";
const ES_PACKAGE: &str = "{\"name\": \"app\", \"type\": \"module\"}\n";

#[test]
fn typescript_the_module_system_a_config_and_a_package_declare_is_part_of_the_cache_key() {
    let main = "const fs = require(\"fs\");\n";
    let project = configured("typescript.no-common-js", &[("package.json", COMMONJS_PACKAGE), ("tsconfig.json", VERBATIM), ("src/main.ts", main)]);
    assert_eq!(project.check().0.len(), 0, "a CommonJS file under verbatimModuleSyntax");
    follows(&project, &[
        ("package.json", ES_PACKAGE, 1),
        ("package.json", COMMONJS_PACKAGE, 0),
        ("tsconfig.json", LOOSE, 1),
        ("tsconfig.json", VERBATIM, 0),
        ("tsconfig.base.json", "{\"compilerOptions\": {\"verbatimModuleSyntax\": true}}\n", 0),
        ("tsconfig.json", EXTENDING, 0),
        ("tsconfig.base.json", "{\"compilerOptions\": {\"verbatimModuleSyntax\": false}}\n", 1),
    ]);
}

/// #1415: with decorator metadata a type written on a decorated declaration is read at run time, so
/// the import of a file with a decorator need not be `import type`.
#[test]
fn typescript_the_decorator_options_of_a_config_are_part_of_the_cache_key() {
    let main = "import { Repo } from './repo';\n\n@sealed\nexport class Service {\n  constructor(readonly repo: Repo) {}\n}\n";
    let both = "{\"compilerOptions\": {\"experimentalDecorators\": true, \"emitDecoratorMetadata\": true}}\n";
    let one = "{\"compilerOptions\": {\"experimentalDecorators\": true}}\n";
    let project = configured("typescript.consistent-type-imports", &[("tsconfig.json", both), ("src/main.ts", main)]);
    assert_eq!(project.check().0.len(), 0, "a decorated file with decorator metadata");
    follows(&project, &[("tsconfig.json", one, 1), ("tsconfig.json", both, 0), ("src/main.ts", &main.replace("@sealed\n", ""), 1)]);
}

#[test]
fn typescript_the_tailwind_version_a_package_declares_is_part_of_the_cache_key() {
    let view = "export const view = <div className=\"w-4 h-4\" />;\n";
    let older = "{\"devDependencies\": {\"tailwindcss\": \"^3.3.0\"}}\n";
    let newer = "{\"devDependencies\": {\"tailwindcss\": \"^3.4.0\"}}\n";
    let project = configured("typescript.use-tailwind-shorthand-classes", &[("package.json", older), ("src/view.tsx", view)]);
    assert_eq!(project.check().0.len(), 0, "Tailwind 3.3 has no size class");
    follows(&project, &[("package.json", newer, 1), ("package.json", older, 0), ("package.json", "{}\n", 0), ("package.json", newer, 1), ("src/package.json", older, 0)]);
}
