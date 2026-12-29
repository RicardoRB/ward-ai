//! Which packages share a source root (#1406). The analyzer looks for the crate of a file only
//! among the crates of its source root, so each package has a root of its own, as in a workspace
//! read from `cargo`, and a question about a file works out its package alone. Packages of which
//! one can hold a file of the other in a crate share a root: a package inside the `src` folder of
//! another, and packages of which a file names a file of the other, as `#[path]` and `include!` do.
use super::layout::Package;
use std::collections::{BTreeMap, BTreeSet};

/// The group of every file and, by the number of a package, the package whose group it is in.
pub(super) struct Roots {
    /// The directory of each package, then none: the files outside every package.
    directories: Vec<String>,
    parents: Vec<usize>,
}

impl Roots {
    /// The groups of the files of `units` (path, text) in `packages`.
    pub(super) fn of(units: &[(&str, &str)], packages: &[Package]) -> Roots {
        let mut directories: Vec<String> = packages.iter().map(|package| package.directory.clone()).collect();
        // The files outside every package: a package at the root holds them itself.
        if !directories.iter().any(String::is_empty) {
            directories.push(String::new());
        }
        let mut roots = Roots { parents: (0..directories.len()).collect(), directories };
        roots.join_nested();
        roots.join_named(units);
        roots
    }

    /// The number of the source root of the file at `path`: the groups are numbered from zero.
    pub(super) fn of_file(&self, path: &str) -> usize {
        let group = self.find(self.package_of(path));
        (0..group).filter(|&other| self.find(other) == other).count()
    }

    /// How many source roots the project has.
    pub(super) fn count(&self) -> usize {
        (0..self.parents.len()).filter(|&package| self.find(package) == package).count()
    }

    /// The package whose directory holds `path` most closely.
    fn package_of(&self, path: &str) -> usize {
        let holds = |directory: &str| directory.is_empty() || path.strip_prefix(directory).is_some_and(|rest| rest.starts_with('/'));
        self.directories.iter().enumerate().filter(|(_, directory)| holds(directory)).max_by_key(|(_, directory)| directory.len()).map_or(0, |(package, _)| package)
    }

    fn find(&self, package: usize) -> usize {
        let parent = self.parents[package];
        if parent == package { package } else { self.find(parent) }
    }

    fn join(&mut self, one: usize, other: usize) {
        let (one, other) = (self.find(one), self.find(other));
        self.parents[one.max(other)] = one.min(other);
    }

    /// A module of a package can name a folder under its `src` without saying where it is.
    fn join_nested(&mut self) {
        for outer in 0..self.directories.len() {
            let src = match self.directories[outer].as_str() {
                "" => "src".to_owned(),
                directory => format!("{directory}/src"),
            };
            for inner in 0..self.directories.len() {
                if self.directories[inner] == src || self.directories[inner].starts_with(&format!("{src}/")) {
                    self.join(outer, inner);
                }
            }
        }
    }

    /// Joins the group of each file with the groups of the files and folders its strings name.
    fn join_named(&mut self, units: &[(&str, &str)]) {
        let files: BTreeSet<&str> = units.iter().map(|(path, _)| *path).collect();
        let folders = folders_of(&files);
        for (path, text) in units {
            let own = self.package_of(path);
            for named in named_files(text) {
                for target in resolved(path, &self.directories[own], named) {
                    if files.contains(target.as_str()) {
                        let other = self.package_of(&target);
                        self.join(own, other);
                    }
                }
            }
            for named in named_paths(text) {
                for target in resolved(path, &self.directories[own], named) {
                    for file in folders.get(target.as_str()).into_iter().flatten() {
                        let other = self.package_of(file);
                        self.join(own, other);
                    }
                }
            }
        }
    }
}

/// Every folder of `files` with the files below it; the root of the project is the empty folder.
fn folders_of<'a>(files: &BTreeSet<&'a str>) -> BTreeMap<&'a str, Vec<&'a str>> {
    let mut folders: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for file in files {
        folders.entry("").or_default().push(file);
        for (end, _) in file.match_indices('/') {
            folders.entry(&file[..end]).or_default().push(file);
        }
    }
    folders
}

/// What the strings of `text` that end in `.rs` hold.
fn named_files(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices(".rs\"").filter_map(|(found, _)| {
        let before = &text[..found + ".rs".len()];
        before.rfind('"').map(|open| &before[open + 1..])
    })
}

/// What the `path = "…"` of the attributes of `text` name, which may be a folder.
fn named_paths(text: &str) -> impl Iterator<Item = &str> {
    text.match_indices("path").filter_map(|(found, word)| {
        let value = text[found + word.len()..].trim_start().strip_prefix('=')?.trim_start().trim_start_matches(['r', '#']).strip_prefix('"')?;
        value.split_once('"').map(|(named, _)| named)
    })
}

/// The paths of the project that `named`, written in the file at `file`, can stand for: from the
/// folder of the file, from a module folder below it for each `..` that leaves one again, and from
/// the folder of its package, as `CARGO_MANIFEST_DIR` does.
fn resolved(file: &str, package: &str, named: &str) -> Vec<String> {
    let named = named.replace('\\', "/");
    let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
    let modules = named.split('/').filter(|part| *part == "..").count();
    let bases = (0..=modules).map(|depth| format!("{folder}{}", "/?".repeat(depth))).chain([package.to_owned()]);
    bases.filter_map(|base| folded(&base, &named)).collect()
}

/// `relative` below `base` with `.` and `..` folded; none when it leaves the project.
fn folded(base: &str, relative: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in base.split('/').chain(relative.split('/')) {
        match part {
            "." | "" => {}
            ".." => drop(parts.pop()?),
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(directory: &str) -> Package {
        Package { name: "p".to_owned(), directory: directory.to_owned(), edition: "2021".to_owned(), dependencies: Vec::new() }
    }

    /// Whether the files of the two paths share a source root.
    fn shared(directories: &[&str], units: &[(&str, &str)], one: &str, other: &str) -> bool {
        let packages: Vec<Package> = directories.iter().map(|directory| package(directory)).collect();
        let roots = Roots::of(units, &packages);
        assert!(roots.of_file(one) < roots.count() && roots.of_file(other) < roots.count());
        roots.of_file(one) == roots.of_file(other)
    }

    const TWO: [&str; 2] = ["crates/a", "crates/b"];
    const A: &str = "crates/a/src/lib.rs";
    const B: &str = "crates/b/src/lib.rs";

    #[test]
    fn packages_that_name_no_file_of_each_other_have_their_own_roots() {
        let text = "mod x;\nconst N: &str = \"lib.rs\";\nconst M: &str = \"..\";\n#[path = \"x.rs\"]\nmod y;\n";
        assert!(!shared(&TWO, &[(A, text), (B, ""), ("crates/a/src/x.rs", "")], A, B));
    }

    #[test]
    fn a_package_whose_name_starts_with_the_name_of_another_is_not_inside_it() {
        assert!(!shared(&["crates/a", "crates/ab"], &[(A, ""), ("crates/ab/src/lib.rs", "")], A, "crates/ab/src/lib.rs"));
    }

    #[test]
    fn a_string_that_names_a_file_of_another_package_joins_them() {
        for text in ["include!(\"../../b/src/lib.rs\");", "include!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../b/src/lib.rs\"));", "#[path = r\"..\\..\\b\\src\\lib.rs\"]\nmod b;", "mod m { mod n { #[path = \"../../../../b/src/lib.rs\"] mod b; } }"] {
            assert!(shared(&TWO, &[(A, text), (B, "")], A, B), "{text}");
        }
    }

    #[test]
    fn a_path_attribute_that_names_a_folder_joins_the_packages_below_it() {
        assert!(shared(&TWO, &[(A, "#[path = \"../../b/src\"]\nmod b { mod x; }"), (B, "")], A, B));
        assert!(shared(&TWO, &[(A, "#[path = \"../..\"]\nmod all {}"), (B, "")], A, B));
    }

    #[test]
    fn files_outside_every_package_join_who_names_them_and_what_they_name() {
        let units = [(A, "include!(\"../../../all.rs\");"), ("all.rs", "include!(\"crates/b/src/lib.rs\");"), (B, "")];
        assert!(shared(&TWO, &units, A, B));
        assert!(!shared(&TWO, &[(A, ""), (B, ""), ("all.rs", "")], A, "all.rs"));
    }

    #[test]
    fn a_package_inside_the_source_folder_of_another_shares_its_root() {
        assert!(shared(&["", "src/inner"], &[("src/lib.rs", ""), ("src/inner/mod.rs", "")], "src/lib.rs", "src/inner/mod.rs"));
        assert!(!shared(&["", "crates/a"], &[("src/lib.rs", ""), (A, "")], "src/lib.rs", A));
    }
}
