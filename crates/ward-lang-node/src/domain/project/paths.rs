//! Project-relative paths of TypeScript and JavaScript files, and the resolution of a relative
//! module specifier to the project file it names, as Node and TypeScript look files up.

use std::collections::BTreeSet;

/// The extensions a file import may omit, in the order Node and TypeScript try them.
const EXTENSIONS: [&str; 9] = [
    ".ts", ".tsx", ".d.ts", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs",
];

/// The TypeScript sources a JavaScript extension in an import may name instead.
const SUBSTITUTIONS: [(&str, &[&str]); 4] = [
    (".js", &[".ts", ".tsx", ".d.ts"]),
    (".jsx", &[".tsx"]),
    (".mjs", &[".mts", ".d.mts"]),
    (".cjs", &[".cts", ".d.cts"]),
];

const INDEX: &str = "/index";

/// The directory of a file path, or the root when the path has no directory.
#[must_use]
pub fn parent(path: &str) -> &str {
    path.rfind('/').map_or("", |slash| &path[..slash])
}

/// `relative` joined onto `directory`, with `.` and `..` normalized; none when the result would
/// leave the project root.
#[must_use]
pub fn join(directory: &str, relative: &str) -> Option<String> {
    let mut segments: Vec<&str> = Vec::new();
    for part in directory.split('/').chain(relative.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                segments.pop()?;
            }
            _ => segments.push(part),
        }
    }
    Some(segments.join("/"))
}

/// The file that `base` names: the file itself, then the file with each extension, then the `index`
/// file of a directory of that name. A JavaScript extension also names the TypeScript sources it
/// compiles from, after the exact file has been tried.
#[must_use]
pub fn file(files: &BTreeSet<String>, base: &str) -> Option<String> {
    if files.contains(base) {
        return Some(base.to_owned());
    }
    EXTENSIONS
        .iter()
        .map(|extension| format!("{base}{extension}"))
        .chain(
            EXTENSIONS
                .iter()
                .map(|extension| format!("{base}{INDEX}{extension}")),
        )
        .find(|candidate| files.contains(candidate))
        .or_else(|| substituted(files, base))
}

fn substituted(files: &BTreeSet<String>, base: &str) -> Option<String> {
    SUBSTITUTIONS
        .iter()
        .filter_map(|(from, to)| base.strip_suffix(from).map(|stem| (stem, *to)))
        .flat_map(|(stem, to)| to.iter().map(move |ext| format!("{stem}{ext}")))
        .find(|candidate| files.contains(candidate))
}

/// Resolves the module specifiers of a project of known files. Only relative specifiers name a
/// project file: the dead-code checks give it no TypeScript configs and no workspace packages, so a
/// bare specifier resolves to nothing.
#[derive(Debug, Clone)]
pub struct ModuleResolver {
    files: BTreeSet<String>,
}

impl ModuleResolver {
    /// The resolver over the project files `files`.
    #[must_use]
    pub const fn new(files: BTreeSet<String>) -> Self {
        Self { files }
    }

    /// The project file that `specifier`, written in `from`, names.
    #[must_use]
    pub fn resolve(&self, from: &str, specifier: &str) -> Option<String> {
        if is_relative(specifier) {
            return join(parent(from), specifier).and_then(|base| file(&self.files, &base));
        }
        None
    }
}

fn is_relative(specifier: &str) -> bool {
    specifier.starts_with("./")
        || specifier.starts_with("../")
        || specifier == "."
        || specifier == ".."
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
