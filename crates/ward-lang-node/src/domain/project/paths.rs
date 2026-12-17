//! Project-relative paths of TypeScript and JavaScript files, and the lookup of the project file a
//! relative module path names, as Node and TypeScript look files up.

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
    if base.is_empty() {
        // the project root: its index file has no folder in front of it
        return EXTENSIONS.iter().map(|extension| format!("index{extension}")).find(|candidate| files.contains(candidate));
    }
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

#[cfg(test)]
mod root_tests {
    use super::file;
    use std::collections::BTreeSet;

    #[test]
    fn the_project_root_names_its_index_file() {
        let files: BTreeSet<String> = ["index.js", "lib/a.js"].into_iter().map(str::to_owned).collect();
        assert_eq!(file(&files, ""), Some("index.js".to_owned()));
        assert_eq!(file(&BTreeSet::new(), ""), None);
    }
}
