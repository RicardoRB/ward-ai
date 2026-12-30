//! What a Node project declares about its module names, read from its manifests and TypeScript
//! configs. Every path is project-root-relative with `/` separators, and the root is `""`.

use std::collections::BTreeSet;

/// The files, TypeScript configs and workspace packages of a project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NodeProjectLayout {
    /// The TypeScript and JavaScript files of the run.
    pub files: BTreeSet<String>,
    /// The TypeScript configs, each covering the files under its directory.
    pub tsconfigs: Vec<NodeTsConfig>,
    /// The workspace packages, the root package included when it has a name.
    pub packages: Vec<NodePackage>,
}

/// One TypeScript config's effective module options, with inherited `extends` values merged.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NodeTsConfig {
    /// The directory of the config.
    pub directory: String,
    /// The `baseUrl`, when one applies.
    pub base_url: Option<String>,
    /// The directory that `paths` targets are relative to.
    pub paths_base: Option<String>,
    /// The `paths` patterns and their targets, in declaration order.
    pub paths: Vec<(String, Vec<String>)>,
    /// `noUncheckedIndexedAccess`, when the config or one it extends sets it.
    pub unchecked_index: Option<bool>,
    /// `strict`, when the config or one it extends sets it.
    pub strict: Option<bool>,
    /// `strictBindCallApply`. While a config and its bases are read it is what one of them sets; in
    /// a layout it is the value that applies to the files: the option, else `strict`, else off when
    /// every config it references is off. `None` is not known: the default of `strict` is not the
    /// same in every compiler version (it became true in TypeScript 6).
    pub strict_bind: Option<bool>,
}

/// A workspace package read from its `package.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NodePackage {
    /// The package name.
    pub name: String,
    /// The directory of the package.
    pub directory: String,
    /// The `exports` entries by subpath, in declaration order, each with its conditions in order.
    pub exports: Vec<(String, Vec<ExportEntry>)>,
    /// The `types` field.
    pub types: Option<String>,
    /// The `module` field.
    pub module: Option<String>,
    /// The `main` field.
    pub main: Option<String>,
}

/// One `exports` target and the nested conditions that select it, outermost first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportEntry {
    /// The condition names that must all hold, in order.
    pub conditions: Vec<String>,
    /// The target path, relative to the package directory.
    pub target: String,
}
