//! What the files of a project are compiled to (#1369): the version each language targets, and for
//! TypeScript and JavaScript the module system and library of the nearest `package.json` and
//! `tsconfig.json`, with its `extends` chain.

use super::node_dependencies::{compiler_option, read};
use crate::infrastructure::project::FileTargetVersions;
use serde_json::Value;
use std::path::{Path, PathBuf};
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_native_gates::domain::target_version::TargetVersions;

/// The `module` values under which a package without `"type": "module"` is CommonJS.
const COMMONJS_MODULES: [&str; 5] = ["commonjs", "node16", "node18", "node20", "nodenext"];
/// The targets and libraries that have the `at` method.
const WITH_AT: [&str; 5] = ["es2022", "es2023", "es2024", "es2025", "esnext"];
/// The parts of the ES2022 library that declare `at`.
const AT_PARTS: [&str; 2] = ["es2022.array", "es2022.string"];

/// Reads the build files under the project root.
pub struct NodeTargetVersions;

impl TargetVersions for NodeTargetVersions {
    fn detect(&self, root: &Path, language: AnalysisLanguage, file: &str) -> Option<u32> {
        FileTargetVersions.detect(root, language, file)
    }

    fn is_commonjs(&self, root: &Path, file: &str) -> bool {
        let extension = Path::new(file).extension().and_then(|extension| extension.to_str()).unwrap_or_default();
        match extension {
            "cjs" | "cts" => true,
            "mjs" | "mts" => false,
            _ => {
                let commonjs_package = nearest(root, file, "package.json").is_some_and(|manifest| read(&manifest).get("type").and_then(Value::as_str) != Some("module"));
                commonjs_package && option(root, file, "module").and_then(lowercase).is_some_and(|module| COMMONJS_MODULES.contains(&module.as_str()))
            }
        }
    }

    fn lacks_at_method(&self, root: &Path, file: &str) -> bool {
        // A written `lib` replaces the libraries of the target.
        if let Some(Value::Array(libraries)) = option(root, file, "lib") {
            return !libraries.into_iter().filter_map(lowercase).any(|library| WITH_AT.contains(&library.as_str()) || AT_PARTS.contains(&library.as_str()));
        }
        option(root, file, "target").and_then(lowercase).is_some_and(|target| !WITH_AT.contains(&target.as_str()))
    }
}

fn lowercase(value: Value) -> Option<String> {
    value.as_str().map(str::to_ascii_lowercase)
}

/// The compiler option `key` of the `tsconfig.json` nearest to `file`.
fn option(root: &Path, file: &str, key: &str) -> Option<Value> {
    compiler_option(root, &nearest(root, file, "tsconfig.json")?, key)
}

/// The file named `name` in the folder of `file` or in the nearest one above, up to the root.
fn nearest(root: &Path, file: &str, name: &str) -> Option<PathBuf> {
    Path::new(file).ancestors().skip(1).map(|folder| root.join(folder).join(name)).find(|found| found.is_file())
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
        let targets = NodeTargetVersions;
        let commonjs = |file| targets.is_commonjs(&root, file);
        let lacks = |file| targets.lacks_at_method(&root, file);
        assert!(commonjs("src/a.ts") && commonjs("esm/a.cts") && commonjs("lib/a.ts"));
        assert!(!commonjs("esm/a.ts") && !commonjs("new/a.ts") && !commonjs("src/a.mts") && !commonjs("bare/a.ts"));
        assert!(lacks("src/a.ts") && lacks("esm/a.ts"));
        assert!(!lacks("new/a.ts") && !lacks("lib/a.ts") && !lacks("bare/a.ts"));
        fs::remove_dir_all(root).unwrap();
    }
}
