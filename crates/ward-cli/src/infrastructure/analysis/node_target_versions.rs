//! What the files of a project are compiled to (#1369): the version each language targets, and for
//! TypeScript and JavaScript the module system and library of the nearest `package.json` and
//! `tsconfig.json`, with its `extends` chain.

use super::node_dependencies::{compiler_options, read};
use crate::infrastructure::project::{FileTargetVersions, dotnet_owning_build};
use ward_analysis_api::domain::types::BuildTargets;
use ward_lang_csharp::domain::newer::lowest_language;
use serde_json::{Map, Value};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_lang_node::domain::dependency::NodePackage;
use ward_native_gates::domain::target_version::{CompileSettings, TargetVersions};

/// The `module` values under which a package without `"type": "module"` is CommonJS.
const COMMONJS_MODULES: [&str; 5] = ["commonjs", "node16", "node18", "node20", "nodenext"];
/// The targets and libraries that have the `at` method.
const WITH_AT: [&str; 5] = ["es2022", "es2023", "es2024", "es2025", "esnext"];
/// The parts of the ES2022 library that declare `at`.
const AT_PARTS: [&str; 2] = ["es2022.array", "es2022.string"];

/// Reads the build files under the project root. The C# version comes from the one reading of the
/// project files that the C# rules share.
pub struct NodeTargetVersions;

impl TargetVersions for NodeTargetVersions {
    fn detect(&self, root: &Path, language: AnalysisLanguage, file: &str) -> Option<u32> {
        if language == AnalysisLanguage::CSharp {
            return csharp_version(root, file);
        }
        FileTargetVersions.detect(root, language, file)
    }

    fn compile_settings(&self, root: &Path) -> Box<dyn CompileSettings> {
        Box::new(NodeSettings::new(root))
    }
}

/// The lowest C# version that compiles the project of `file`; none when the project does not tell.
fn csharp_version(root: &Path, file: &str) -> Option<u32> {
    let project = dotnet_owning_build(root, file)?;
    lowest_language(&BuildTargets { target_frameworks: project.target_frameworks, lang_version: project.lang_version })
}

/// The settings of one pass: every folder is looked up once and every `package.json` and
/// `tsconfig.json` is read once.
struct NodeSettings {
    root: PathBuf,
    /// The nearest file of a name, by folder and name.
    nearest: HashMap<(PathBuf, &'static str), Option<PathBuf>>,
    /// Whether a `package.json` leaves out `"type": "module"`.
    commonjs_packages: HashMap<PathBuf, bool>,
    configs: HashMap<PathBuf, Compiled>,
    packages: OnceCell<Vec<NodePackage>>,
}

/// What a `tsconfig.json` says, with its `extends` chain.
#[derive(Clone, Copy)]
struct Compiled {
    commonjs: bool,
    lacks_at: bool,
}

impl NodeSettings {
    fn new(root: &Path) -> Self {
        Self { root: root.to_path_buf(), nearest: HashMap::new(), commonjs_packages: HashMap::new(), configs: HashMap::new(), packages: OnceCell::new() }
    }

    /// The file named `name` in the folder of `file` or in the nearest one above, up to the root.
    fn nearest(&mut self, file: &str, name: &'static str) -> Option<PathBuf> {
        let folder = Path::new(file).parent()?.to_path_buf();
        let root = &self.root;
        self.nearest
            .entry((folder, name))
            .or_insert_with_key(|(folder, name)| folder.ancestors().map(|folder| root.join(folder).join(name)).find(|found| found.is_file()))
            .clone()
    }

    fn compiled(&mut self, file: &str) -> Option<Compiled> {
        let config = self.nearest(file, "tsconfig.json")?;
        let (root, packages) = (&self.root, &self.packages);
        Some(*self.configs.entry(config).or_insert_with_key(|config| compiled(&compiler_options(root, config, packages))))
    }
}

impl CompileSettings for NodeSettings {
    fn is_commonjs(&mut self, file: &str) -> bool {
        let extension = Path::new(file).extension().and_then(|extension| extension.to_str()).unwrap_or_default();
        match extension {
            "cjs" | "cts" => true,
            "mjs" | "mts" => false,
            _ => {
                let Some(manifest) = self.nearest(file, "package.json") else { return false };
                let commonjs = *self.commonjs_packages.entry(manifest).or_insert_with_key(|manifest| read(manifest).get("type").and_then(Value::as_str) != Some("module"));
                commonjs && self.compiled(file).is_some_and(|compiled| compiled.commonjs)
            }
        }
    }

    fn lacks_at_method(&mut self, file: &str) -> bool {
        self.compiled(file).is_some_and(|compiled| compiled.lacks_at)
    }
}

fn compiled(options: &Map<String, Value>) -> Compiled {
    let commonjs = options.get("module").and_then(lowercase).is_some_and(|module| COMMONJS_MODULES.contains(&module.as_str()));
    // A written `lib` replaces the libraries of the target.
    let lacks_at = match options.get("lib") {
        Some(Value::Array(libraries)) => !libraries.iter().filter_map(lowercase).any(|library| WITH_AT.contains(&library.as_str()) || AT_PARTS.contains(&library.as_str())),
        _ => options.get("target").and_then(lowercase).is_some_and(|target| !WITH_AT.contains(&target.as_str())),
    };
    Compiled { commonjs, lacks_at }
}

fn lowercase(value: &Value) -> Option<String> {
    value.as_str().map(str::to_ascii_lowercase)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    #[test]
    fn the_nearest_package_and_config_decide_the_module_system_and_the_library() {
        let root = std::env::temp_dir().join(format!("ward-node-targets-{}", std::process::id()));
        write(&root, "package.json", r#"{"type": "commonjs"}"#);
        write(&root, "tsconfig.json", r#"{"compilerOptions": {"module": "CommonJS", "target": "ES2016"}}"#);
        write(&root, "esm/package.json", r#"{"type": "module"}"#);
        write(&root, "new/tsconfig.json", r#"{"extends": "../base", "compilerOptions": {"target": "es2022"}}"#);
        write(&root, "base.json", r#"{"compilerOptions": {"module": "esnext", "target": "es5"}}"#);
        write(&root, "lib/tsconfig.json", r#"{"extends": "../tsconfig.json", "compilerOptions": {"lib": ["DOM", "ES2022.Array"]}}"#);
        write(&root, "bare/tsconfig.json", "{}");
        let mut settings = NodeSettings::new(&root);
        let mut commonjs = |file| settings.is_commonjs(file);
        let mut settings = NodeSettings::new(&root);
        let mut lacks = |file| settings.lacks_at_method(file);
        assert!(commonjs("src/a.ts") && commonjs("esm/a.cts") && commonjs("lib/a.ts"));
        assert!(!commonjs("esm/a.ts") && !commonjs("new/a.ts") && !commonjs("src/a.mts") && !commonjs("bare/a.ts"));
        assert!(lacks("src/a.ts") && lacks("esm/a.ts"));
        assert!(!lacks("new/a.ts") && !lacks("lib/a.ts") && !lacks("bare/a.ts"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn one_pass_reads_each_config_once_and_lists_packages_only_for_a_package_name() {
        let root = std::env::temp_dir().join(format!("ward-node-once-{}", std::process::id()));
        write(&root, "package.json", r#"{"name": "r", "workspaces": ["packages/*"]}"#);
        write(&root, "packages/shared/package.json", r#"{"name": "@r/shared"}"#);
        write(&root, "packages/shared/tsconfig.json", r#"{"compilerOptions": {"target": "es5"}}"#);
        write(&root, "tsconfig.json", r#"{"extends": "./packages/shared/tsconfig"}"#);
        write(&root, "named/tsconfig.json", r#"{"extends": "@r/shared"}"#);
        let mut settings = NodeSettings::new(&root);
        assert!(settings.lacks_at_method("src/a.ts"));
        assert!(settings.packages.get().is_none(), "a path needs no list of packages");
        assert!(settings.lacks_at_method("named/a.ts"));
        assert!(settings.packages.get().is_some());

        // An edit is not seen by the pass that already read the config, and is by the next one.
        write(&root, "packages/shared/tsconfig.json", r#"{"compilerOptions": {"target": "es2022"}}"#);
        assert!(settings.lacks_at_method("src/b.ts") && settings.lacks_at_method("named/b.ts"));
        assert!(!NodeSettings::new(&root).lacks_at_method("src/b.ts"));
        fs::remove_dir_all(root).unwrap();
    }
}
