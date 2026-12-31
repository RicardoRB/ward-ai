//! The TypeScript files that the compiler takes as CommonJS under `verbatimModuleSyntax`: they
//! cannot hold ES import syntax. A `.cts` file is CommonJS and an `.mts` file is not; the other
//! files follow `module` of the `tsconfig.json` of the nearest folder up the path, and under the
//! `node16`, `node18`, `node20` and `nodenext` modules the `type` of the nearest `package.json`.
//! A relative `extends` is followed to a `tsconfig.json` or `tsconfig.base.json` of the project;
//! a config of another name or of a package is not read, and then what it says is unknown.
//! The same configs say whether the compiler emits decorator metadata, which reads the types of
//! decorated declarations at run time.

use super::runtime::nearest;
use crate::domain::dependency::tsconfig_text;
use crate::domain::project::manifest::{NodeManifest, Value};
use crate::domain::project::paths::{join, parent};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const TSCONFIG: &str = "tsconfig.json";
const JSON_SUFFIX: &str = ".json";
const MAX_EXTENDS_DEPTH: usize = 10;
/// The `module` values under which the `type` of the package says what a file is.
const BY_PACKAGE_TYPE: [&str; 4] = ["node16", "node18", "node20", "nodenext"];

/// What a config says of the options, its `extends` chain included.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Options {
    module: Option<String>,
    verbatim: Option<bool>,
    experimental_decorators: Option<bool>,
    decorator_metadata: Option<bool>,
}

impl Options {
    fn emits_decorator_metadata(&self) -> bool {
        self.experimental_decorators == Some(true) && self.decorator_metadata == Some(true)
    }
}

/// The options of each folder with a `tsconfig.json`, and whether each folder with a
/// `package.json` is a package of ES modules. Both are empty when no config writes
/// `verbatimModuleSyntax: true` or both decorator options.
#[derive(Clone, Debug, Default)]
pub struct ModuleSystems {
    configs: BTreeMap<String, Options>,
    es_packages: BTreeMap<String, bool>,
}

impl ModuleSystems {
    /// What the configs among `files` declare, by their project-relative paths.
    #[must_use]
    pub fn read(files: &BTreeMap<String, String>) -> Self {
        let configs: BTreeMap<String, Options> = files
            .keys()
            .filter(|path| is_named(path, TSCONFIG))
            .map(|path| (parent(path).to_owned(), options(files, path, 0)))
            .collect();
        if !configs
            .values()
            .any(|options| options.verbatim == Some(true) || options.emits_decorator_metadata())
        {
            return Self::default();
        }
        let es_packages = files
            .iter()
            .filter(|(path, _)| is_named(path, "package.json"))
            .map(|(path, text)| (parent(path).to_owned(), is_es_package(text)))
            .collect();
        Self { configs, es_packages }
    }

    /// Whether the compiler takes the file at `path` as CommonJS and forbids it ES import syntax.
    #[must_use]
    pub fn is_verbatim_commonjs(&self, path: &str) -> bool {
        let Some(config) = nearest(&self.configs, path).filter(|config| config.verbatim == Some(true)) else {
            return false;
        };
        let extension = path.rsplit_once('.').map_or("", |(_, extension)| extension);
        match extension {
            "cts" => true,
            "mts" => false,
            _ => match config.module.as_deref() {
                Some("commonjs") => true,
                Some(module) if BY_PACKAGE_TYPE.contains(&module) => !nearest(&self.es_packages, path).copied().unwrap_or(false),
                _ => false,
            },
        }
    }

    /// Whether the config of the file has `experimentalDecorators` and `emitDecoratorMetadata`.
    #[must_use]
    pub fn emits_decorator_metadata(&self, path: &str) -> bool {
        nearest(&self.configs, path).is_some_and(Options::emits_decorator_metadata)
    }

    /// Text that changes when what a folder declares does; empty when no config sets an option.
    #[must_use]
    pub fn digest(&self) -> String {
        let mut digest = String::new();
        for (folder, options) in &self.configs {
            let _ = write!(
                digest,
                "config:{folder}={:?},{:?},{};",
                options.module,
                options.verbatim,
                options.emits_decorator_metadata()
            );
        }
        for (folder, es) in &self.es_packages {
            let _ = write!(digest, "package:{folder}={es};");
        }
        digest
    }
}

fn is_named(path: &str, name: &str) -> bool {
    path.rsplit('/').next() == Some(name) && !path.contains("node_modules/")
}

fn is_es_package(text: &str) -> bool {
    tsconfig_text::parse(text).is_some_and(|manifest| manifest.text("type") == Some("module"))
}

/// The options of the config at `path`: its own over those of the configs it extends, a later
/// one of a list over an earlier.
fn options(files: &BTreeMap<String, String>, path: &str, depth: usize) -> Options {
    let Some(config) = files.get(path).and_then(|text| tsconfig_text::parse(text)) else {
        return Options::default();
    };
    let mut found = Options::default();
    for base in bases(&config).into_iter().filter(|_| depth < MAX_EXTENDS_DEPTH) {
        if let Some(base) = config_file(files, parent(path), base) {
            let inherited = options(files, &base, depth + 1);
            found.module = inherited.module.or(found.module);
            found.verbatim = inherited.verbatim.or(found.verbatim);
            found.experimental_decorators = inherited.experimental_decorators.or(found.experimental_decorators);
            found.decorator_metadata = inherited.decorator_metadata.or(found.decorator_metadata);
        }
    }
    for member in config.entries("compilerOptions") {
        match (member.key.as_str(), &member.value) {
            ("module", Value::Text(module)) => found.module = Some(module.to_ascii_lowercase()),
            ("verbatimModuleSyntax", Value::Bool(verbatim)) => found.verbatim = Some(*verbatim),
            ("experimentalDecorators", Value::Bool(on)) => found.experimental_decorators = Some(*on),
            ("emitDecoratorMetadata", Value::Bool(on)) => found.decorator_metadata = Some(*on),
            _ => {}
        }
    }
    found
}

fn bases(config: &NodeManifest) -> Vec<&str> {
    match config.member("extends").map(|member| &member.value) {
        Some(Value::Text(base)) => vec![base],
        Some(Value::Array(bases)) => bases.iter().filter_map(|base| match base {
            Value::Text(base) => Some(base.as_str()),
            _ => None,
        }).collect(),
        _ => Vec::new(),
    }
}

/// The project file that a relative `extends` of a config in `folder` names.
fn config_file(files: &BTreeMap<String, String>, folder: &str, name: &str) -> Option<String> {
    if !name.starts_with("./") && !name.starts_with("../") {
        return None;
    }
    let exact = join(folder, name)?;
    if files.contains_key(&exact) {
        return Some(exact);
    }
    let suffixed = format!("{exact}{JSON_SUFFIX}");
    files.contains_key(&suffixed).then_some(suffixed)
}

#[cfg(test)]
mod tests {
    use super::ModuleSystems;
    use std::collections::BTreeMap;

    fn systems(files: &[(&str, &str)]) -> ModuleSystems {
        ModuleSystems::read(&files.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect::<BTreeMap<_, _>>())
    }

    const VERBATIM: &str = "{\"compilerOptions\": {\"module\": \"nodenext\", \"verbatimModuleSyntax\": true}}";

    #[test]
    fn a_file_is_commonjs_by_its_extension_the_module_option_or_the_package_type() {
        let found = systems(&[("tsconfig.json", VERBATIM), ("esm/package.json", "{\"type\": \"module\"}")]);
        assert!(found.is_verbatim_commonjs("a.ts") && found.is_verbatim_commonjs("esm/a.cts"));
        assert!(!found.is_verbatim_commonjs("a.mts") && !found.is_verbatim_commonjs("esm/a.ts"));
        let fixed = systems(&[("tsconfig.json", "{\"compilerOptions\": {\"module\": \"CommonJS\", \"verbatimModuleSyntax\": true}}"), ("package.json", "{\"type\": \"module\"}")]);
        assert!(fixed.is_verbatim_commonjs("a.ts"));
        let es = systems(&[("tsconfig.json", "{\"compilerOptions\": {\"module\": \"esnext\", \"verbatimModuleSyntax\": true}}")]);
        assert!(!es.is_verbatim_commonjs("a.ts") && es.is_verbatim_commonjs("a.cts"));
    }

    #[test]
    fn decorator_metadata_needs_both_options_and_changes_the_digest() {
        let both = "{\"compilerOptions\": {\"experimentalDecorators\": true, \"emitDecoratorMetadata\": true}}";
        let one = "{\"compilerOptions\": {\"experimentalDecorators\": true}}";
        let found = systems(&[("api/tsconfig.json", both), ("web/tsconfig.json", one)]);
        assert!(found.emits_decorator_metadata("api/a.ts") && !found.emits_decorator_metadata("web/a.ts"));
        assert!(!found.is_verbatim_commonjs("api/a.cts"));
        assert!(!found.digest().is_empty() && systems(&[("tsconfig.json", one)]).digest().is_empty());
    }

    #[test]
    fn the_options_come_through_a_relative_extends_and_a_package_config_is_not_read() {
        let found = systems(&[("tsconfig.json", "{\"extends\": \"./tsconfig.base.json\"}"), ("tsconfig.base.json", VERBATIM)]);
        assert!(found.is_verbatim_commonjs("a.ts"), "{}", found.digest());
        let listed = systems(&[("app/tsconfig.json", "{\"extends\": [\"pkg/config\", \"../base\"]}"), ("base.json", VERBATIM)]);
        assert!(listed.is_verbatim_commonjs("app/a.ts") && !listed.is_verbatim_commonjs("a.ts"));
        assert!(systems(&[("tsconfig.json", "{\"extends\": \"pkg/config\"}")]).digest().is_empty());
    }
}
