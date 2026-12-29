//! Which packages share a source root (#1406). The analyzer looks for the crate of a file only
//! among the crates of its source root, so each package has a root of its own, as in a workspace
//! read from `cargo`, and a question about a file works out its package alone. Packages of which
//! one can hold a file of the other in a crate share a root: a package inside the `src` folder of
//! another, and packages of which a file names a file of the other, as `#[path]` and `include!` do.
//!
//! The folders of the tests, benches and examples of a package have a root of their own too
//! (#1359): the crate graph always holds those crates, and a question about a file of `src` must
//! not work them out. They share a root with what they name, as packages do.
use super::layout::{Package, folded};
use super::targets::{Kind, Target};
use std::collections::{BTreeMap, BTreeSet};

/// The group of every file and, by the number of a folder, the folder whose group it is in.
pub(super) struct Roots {
    /// The directory of each package, then none for the files outside every package, then the
    /// folders of tests, benches and examples.
    directories: Vec<String>,
    /// How many of the directories are not folders of tests, benches and examples.
    packaged: usize,
    parents: Vec<usize>,
}

impl Roots {
    /// The groups of the files of `units` (path, text) in `packages` with their `targets`.
    pub(super) fn of(units: &[(&str, &str)], packages: &[Package], targets: &[Target]) -> Roots {
        let mut directories: Vec<String> = packages.iter().map(|package| package.directory.clone()).collect();
        // The files outside every package: a package at the root holds them itself.
        if !directories.iter().any(String::is_empty) {
            directories.push(String::new());
        }
        let packaged = directories.len();
        let apart: BTreeSet<String> = targets.iter().filter_map(|target| folder_apart(target, packages, targets)).filter(|folder| !directories.contains(folder)).collect();
        directories.extend(apart);
        let mut roots = Roots { parents: (0..directories.len()).collect(), directories, packaged };
        roots.join_nested();
        roots.join_named(units);
        roots
    }

    /// The number of the source root of the file at `path`: the groups are numbered from zero.
    pub(super) fn of_file(&self, path: &str) -> usize {
        let group = self.find(self.package_of(path));
        (0..group).filter(|&other| self.find(other) == other).count()
    }

    /// The number of the source root of the file at `path` when that root holds only tests, benches
    /// and examples; none for a file whose root also holds other code.
    pub(super) fn apart(&self, path: &str) -> Option<usize> {
        (self.find(self.package_of(path)) >= self.packaged).then(|| self.of_file(path))
    }

    /// How many source roots the project has.
    pub(super) fn count(&self) -> usize {
        (0..self.parents.len()).filter(|&package| self.find(package) == package).count()
    }

    /// The folder, of a package or of its tests, that holds `path` most closely.
    fn package_of(&self, path: &str) -> usize {
        deepest(&self.directories, path)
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
            // What `CARGO_MANIFEST_DIR` stands for.
            let manifest = self.directories[deepest(&self.directories[..self.packaged], path)].clone();
            for named in named_files(text) {
                for target in resolved(path, &manifest, named) {
                    if files.contains(target.as_str()) {
                        let other = self.package_of(&target);
                        self.join(own, other);
                    }
                }
            }
            for named in named_paths(text) {
                for target in resolved(path, &manifest, named) {
                    for file in folders.get(target.as_str()).into_iter().flatten() {
                        let other = self.package_of(file);
                        self.join(own, other);
                    }
                }
            }
        }
    }
}

/// The number of the folder of `directories` that holds `path` most closely.
fn deepest(directories: &[String], path: &str) -> usize {
    let held = |(_, directory): &(usize, &String)| holds(directory, path);
    directories.iter().enumerate().filter(held).max_by_key(|(_, directory)| directory.len()).map_or(0, |(number, _)| number)
}

/// Whether `path` lies below the folder `directory`.
fn holds(directory: &str, path: &str) -> bool {
    directory.is_empty() || path.strip_prefix(directory).is_some_and(|rest| rest.starts_with('/'))
}

/// The folder that gets a source root of its own for `target`, a test, bench or example. None when
/// the folder is a package's own or holds a `src` folder, and when it lies below the folder of the
/// root file of a library or binary of the package, or holds that file: a module of that code can
/// be in it, as `mod tests;` beside a `lib.rs` is in `tests/`.
fn folder_apart(target: &Target, packages: &[Package], targets: &[Target]) -> Option<String> {
    if matches!(target.kind, Kind::Lib | Kind::Bin) {
        return None;
    }
    let package = &packages[target.package].directory;
    let usual = folded(package, target.kind.folder())?;
    let folder = if holds(&usual, &target.file) { usual } else { folder_of(&target.file).to_owned() };
    let holds_the_source = holds(&folder, &folded(package, "src").unwrap_or_default());
    let code = targets.iter().filter(|other| other.package == target.package && matches!(other.kind, Kind::Lib | Kind::Bin));
    let beside_code = code.into_iter().any(|code| holds(&folder, &code.file) || holds(folder_of(&code.file), &folder));
    let own = packages.iter().any(|other| other.directory == folder);
    (!own && !holds_the_source && !beside_code).then_some(folder)
}

/// The folder of the file at `path`; the root of the project is the empty folder.
fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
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
    let folder = folder_of(file);
    let modules = named.split('/').filter(|part| *part == "..").count();
    let bases = (0..=modules).map(|depth| format!("{folder}{}", "/?".repeat(depth))).chain([package.to_owned()]);
    bases.filter_map(|base| folded(&base, &named)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(directory: &str) -> Package {
        Package { directory: directory.to_owned(), ..Package::loose() }
    }

    /// Whether the files of the two paths share a source root.
    fn shared(directories: &[&str], units: &[(&str, &str)], one: &str, other: &str) -> bool {
        let packages: Vec<Package> = directories.iter().map(|directory| package(directory)).collect();
        let roots = Roots::of(units, &packages, &[]);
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

    /// Whether each file of `asked` is in a source root of tests, benches and examples alone, in a
    /// package in `crates/a` with the targets `targets`.
    fn apart(targets: &[(Kind, &str)], asked: &[&str]) -> Vec<bool> {
        let packages = [package("crates/a")];
        let targets: Vec<Target> = targets.iter().map(|(kind, file)| Target { kind: *kind, name: "t".to_owned(), file: (*file).to_owned(), package: 0 }).collect();
        let roots = Roots::of(&[], &packages, &targets);
        asked.iter().map(|path| roots.apart(path).is_some()).collect()
    }

    #[test]
    fn the_folders_of_tests_benches_and_examples_have_roots_of_their_own() {
        let targets = [(Kind::Test, "crates/a/tests/u/main.rs"), (Kind::Bench, "crates/a/benches/b.rs"), (Kind::Example, "crates/a/demo/e.rs"), (Kind::Bin, "crates/a/src/bin/x.rs")];
        let asked = ["crates/a/tests/common/mod.rs", "crates/a/benches/b.rs", "crates/a/demo/e.rs", "crates/a/src/bin/x.rs", "crates/a/src/lib.rs", "crates/a/build.rs"];
        assert_eq!(apart(&targets, &asked), [true, true, true, false, false, false]);
    }

    #[test]
    fn a_folder_that_holds_other_code_stays_with_its_package() {
        for file in ["crates/a/t.rs", "crates/a/src/tests/t.rs", "crates/a/src/t.rs", "crates/t.rs", "t.rs"] {
            assert_eq!(apart(&[(Kind::Test, file)], &[file]), [false], "{file}");
        }
        for code in [Kind::Lib, Kind::Bin] {
            let targets = [(Kind::Test, "crates/a/demo/t.rs"), (code, "crates/a/demo/code.rs")];
            assert_eq!(apart(&targets, &["crates/a/demo/t.rs"]), [false]);
        }
    }

    #[test]
    fn a_folder_below_the_root_file_of_a_library_or_binary_stays_with_its_package() {
        for code in [(Kind::Lib, "crates/a/lib.rs"), (Kind::Bin, "crates/a/tools.rs")] {
            let targets = [code, (Kind::Test, "crates/a/tests/t.rs")];
            assert_eq!(apart(&targets, &["crates/a/tests/t.rs"]), [false], "{}", code.1);
        }
        let below = [(Kind::Bin, "crates/a/tools/x.rs"), (Kind::Example, "crates/a/tools/demo/e.rs"), (Kind::Test, "crates/a/tests/t.rs")];
        assert_eq!(apart(&below, &["crates/a/tools/demo/e.rs", "crates/a/tests/t.rs"]), [false, true]);
    }

    #[test]
    fn a_test_folder_shares_the_root_of_what_it_names() {
        let packages = [package("")];
        let targets = [Target { kind: Kind::Test, name: "t".to_owned(), file: "tests/t.rs".to_owned(), package: 0 }];
        let units = [("src/util.rs", ""), ("tests/t.rs", "#[path = \"../src/util.rs\"]\nmod util;\n")];
        let roots = Roots::of(&units, &packages, &targets);
        assert_eq!(roots.of_file("tests/t.rs"), roots.of_file("src/util.rs"));
        assert_eq!(roots.apart("tests/t.rs"), None);
    }
}
