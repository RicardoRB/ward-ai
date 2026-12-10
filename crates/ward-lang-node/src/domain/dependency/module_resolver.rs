//! Resolves the module specifiers of a project of known files, as Node and TypeScript do.

use super::{NodeProjectLayout, NodeTsConfig, declares_alias, resolve, tsconfig_text};
use std::collections::BTreeSet;
use ward_analysis_engine::domain::rule::ProjectFiles;

/// Resolves the module specifiers of a project of known files: a relative specifier, and one that
/// the `paths` or `baseUrl` of the nearest `tsconfig.json` maps to a file. The dead-code checks give
/// it no workspace packages, so any other bare specifier resolves to nothing.
#[derive(Debug, Clone)]
pub struct ModuleResolver {
    layout: NodeProjectLayout,
}

impl ModuleResolver {
    /// The resolver over the project files `files`, with no TypeScript configs.
    #[must_use]
    pub const fn new(files: BTreeSet<String>) -> Self {
        Self::with_configs(files, Vec::new())
    }

    /// The resolver over the project files `files` and the TypeScript configs `tsconfigs`.
    #[must_use]
    pub const fn with_configs(files: BTreeSet<String>, tsconfigs: Vec<NodeTsConfig>) -> Self {
        Self {
            layout: NodeProjectLayout {
                files,
                tsconfigs,
                packages: Vec::new(),
            },
        }
    }

    /// The resolver over `known` files and the `tsconfig` files that `files` holds.
    #[must_use]
    pub fn of_project(known: BTreeSet<String>, files: &ProjectFiles) -> Self {
        let texts = files
            .paths()
            .filter(|path| path.ends_with(".json") && path.contains("tsconfig"))
            .filter_map(|path| Some((path.to_owned(), files.text(path)?.to_owned())))
            .collect();
        Self::with_configs(known, tsconfig_text::read(&texts))
    }

    /// The project file that `specifier`, written in `from`, names.
    #[must_use]
    pub fn resolve(&self, from: &str, specifier: &str) -> Option<String> {
        resolve(&self.layout, from, "static", specifier)
    }

    /// Whether `specifier`, written in `from`, matches a `paths` alias of the nearest TypeScript
    /// config, whether or not a file exists behind it.
    #[must_use]
    pub fn declares_alias(&self, from: &str, specifier: &str) -> bool {
        declares_alias(&self.layout, from, specifier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_specifier_names_a_file_with_an_extension_or_an_index() {
        let files: BTreeSet<String> = ["src/a.ts", "src/lib/index.tsx", "b.ts"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        let resolver = ModuleResolver::new(files);
        assert_eq!(
            resolver.resolve("src/x.ts", "./a"),
            Some("src/a.ts".to_owned())
        );
        assert_eq!(
            resolver.resolve("src/x.ts", "./a.js"),
            Some("src/a.ts".to_owned())
        );
        assert_eq!(
            resolver.resolve("src/x.ts", "./lib"),
            Some("src/lib/index.tsx".to_owned())
        );
        assert_eq!(
            resolver.resolve("src/x.ts", "../b"),
            Some("b.ts".to_owned())
        );
        assert_eq!(resolver.resolve("x.ts", "../b"), None);
        assert_eq!(resolver.resolve("x.ts", "react"), None);
    }
}
