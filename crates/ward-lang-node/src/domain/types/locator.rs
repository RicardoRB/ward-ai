//! Where a module specifier leads among the files of a project and its packages, as 0.12.x
//! `PackageLocator` and `Paths` find it.

use super::files::DeclarationFiles;

const NODE_MODULES: &str = "node_modules";
const SUFFIXES: [&str; 7] = [".d.ts", ".ts", ".tsx", "/index.d.ts", "/index.ts", ".d.mts", ".d.cts"];

/// `path` with its `.` and `..` segments folded; a `..` above the root is dropped.
pub fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        if part == ".." && !parts.is_empty() {
            parts.pop();
        } else if part != "." && !part.is_empty() && part != ".." {
            parts.push(part);
        }
    }
    parts.join("/")
}

/// The directory of `path`, with its trailing slash, empty at the root.
pub fn directory_of(path: &str) -> &str {
    path.rfind('/').map_or("", |slash| &path[..=slash])
}

fn parent(path: &str) -> &str {
    path.rfind('/').map_or("", |slash| &path[..slash])
}

/// The value of the first `"<field>": "<value>"` of `manifest` for one of `fields`.
pub fn string_field(manifest: &str, fields: &[&str]) -> Option<String> {
    let mut from = 0;
    while let Some(start) = manifest[from..].find('"').map(|at| at + from) {
        let end = manifest[start + 1..].find('"').map(|at| at + start + 1)?;
        let key = &manifest[start + 1..end];
        if fields.contains(&key)
            && let Some(value) = value_after(&manifest[end + 1..]) {
                return Some(value);
            }
        from = start + 1;
    }
    None
}

fn value_after(rest: &str) -> Option<String> {
    let rest = rest.trim_start_matches(char::is_whitespace).strip_prefix(':')?;
    let rest = rest.trim_start_matches(char::is_whitespace).strip_prefix('"')?;
    let end = rest.find('"')?;
    (end > 0).then(|| rest[..end].to_owned())
}

/// The `@types` name of a package: `@scope/name` is `scope__name`.
pub fn types_name(package: &str) -> String {
    package.strip_prefix('@').map_or_else(|| package.to_owned(), |scoped| scoped.replace('/', "__"))
}

/// `specifier` without a `node:` prefix.
/// The package directory under the last `node_modules` of `path`, when `path` is a file in it.
pub fn package_directory(path: &str) -> Option<String> {
    let marker = path.rfind("node_modules/")?;
    let segments: Vec<&str> = path[marker + "node_modules/".len()..].split('/').collect();
    let length = if segments[0].starts_with('@') { 2 } else { 1 };
    (segments.len() > length).then(|| format!("{}node_modules/{}", &path[..marker], segments[..length].join("/")))
}

pub fn bare(specifier: &str) -> &str {
    specifier.strip_prefix("node:").unwrap_or(specifier)
}

fn is_script(path: &str) -> bool {
    let Some((_, extension)) = path.rsplit_once('.') else {
        return false;
    };
    let extension = extension.strip_prefix(['c', 'm']).unwrap_or(extension);
    matches!(extension, "js" | "jsx" | "ts" | "tsx") && !path.ends_with('.')
}

/// The file that a `/// <reference path="value">` of `from` names.
pub fn path_target(from: &str, value: &str) -> String {
    normalize(&format!("{}{value}", directory_of(from)))
}

/// The first existing file of `base` as a script, or with one of the declaration suffixes.
pub fn first_existing(files: &dyn DeclarationFiles, base: &str) -> Option<String> {
    if files.exists(base) && is_script(base) {
        return Some(base.to_owned());
    }
    SUFFIXES.iter().map(|suffix| format!("{base}{suffix}")).find(|candidate| files.exists(candidate))
}

/// The file a relative `specifier` names from `from`.
pub fn relative(files: &dyn DeclarationFiles, from: &str, specifier: &str) -> Option<String> {
    first_existing(files, &normalize(&format!("{}{specifier}", directory_of(from))))
}

/// The declaration entry of the installed package that `specifier` names from `from`, looked up in
/// each `node_modules` from the directory of `from` to the root, and in its `@types` package.
pub fn installed(files: &dyn DeclarationFiles, from: &str, specifier: &str) -> Option<String> {
    let segments: Vec<&str> = specifier.split('/').collect();
    let length = if specifier.starts_with('@') { 2 } else { 1 };
    if segments.len() < length {
        return None;
    }
    let name = segments[..length].join("/");
    let subpath = segments[length..].join("/");
    let mut directory = parent(from).to_owned();
    loop {
        let root = if directory.is_empty() { NODE_MODULES.to_owned() } else { format!("{directory}/{NODE_MODULES}") };
        let found = entry(files, &format!("{root}/{name}"), &subpath).or_else(|| entry(files, &format!("{root}/@types/{}", types_name(&name)), &subpath));
        if found.is_some() || directory.is_empty() {
            return found;
        }
        directory = parent(&directory).to_owned();
    }
}

fn entry(files: &dyn DeclarationFiles, package: &str, subpath: &str) -> Option<String> {
    if !files.exists(&format!("{package}/package.json")) && !files.exists(&format!("{package}/index.d.ts")) && subpath.is_empty() {
        return None;
    }
    if !subpath.is_empty() {
        return first_existing(files, &format!("{package}/{subpath}"));
    }
    let manifest = files.read(&format!("{package}/package.json")).unwrap_or_default();
    if let Some(types) = string_field(&manifest, &["types", "typings"]) {
        let named = normalize(&format!("{package}/{types}"));
        if files.exists(&named) {
            return Some(named);
        }
    }
    if let Some(main) = string_field(&manifest, &["main"]) {
        let stem = strip_script_extension(&normalize(&format!("{package}/{main}")));
        if let Some(declared) = first_existing(files, &stem) {
            return Some(declared);
        }
    }
    first_existing(files, &format!("{package}/index"))
}

fn strip_script_extension(path: &str) -> String {
    for extension in [".cjsx", ".mjsx", ".jsx", ".cjs", ".mjs", ".js"] {
        if let Some(stem) = path.strip_suffix(extension) {
            return stem.to_owned();
        }
    }
    path.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_file_names_its_package_directory() {
        assert_eq!(package_directory("node_modules/@s/p/lib/x.d.ts").as_deref(), Some("node_modules/@s/p"));
        assert_eq!(package_directory("a/node_modules/p/index.d.ts").as_deref(), Some("a/node_modules/p"));
        assert_eq!(package_directory("node_modules/p"), None);
        assert_eq!(package_directory("src/x.ts"), None);
    }

    #[test]
    fn paths_fold_and_packages_are_found_by_their_directory() {
        assert_eq!(normalize("a/./b/../c//d"), "a/c/d");
        assert_eq!(normalize("../x"), "x");
        assert_eq!(types_name("@s/p"), "s__p");
        assert_eq!(string_field("{\"name\": \"x\", \"typings\" : \"lib/i.d.ts\"}", &["types", "typings"]).as_deref(), Some("lib/i.d.ts"));
        assert!(is_script("a.d.ts") && is_script("a.mjs") && !is_script("a.json"));
    }
}
