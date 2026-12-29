//! The targets of a package that Cargo would build (#1359): the ones its manifest names and the
//! ones Cargo finds in their default places. Each one is a crate of the loaded project, so the
//! files of binaries, tests, benches and examples have facts like those of a library.
use super::layout::{Package, within};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Lib,
    Bin,
    Test,
    Bench,
    Example,
}

/// The kinds a package can hold several targets of.
const SEVERAL: [Kind; 4] = [Kind::Bin, Kind::Test, Kind::Bench, Kind::Example];

impl Kind {
    /// The manifest table that declares a target of this kind.
    const fn table(self) -> &'static str {
        match self {
            Self::Lib => "lib",
            Self::Bin => "bin",
            Self::Test => "test",
            Self::Bench => "bench",
            Self::Example => "example",
        }
    }

    /// The manifest key that turns off finding targets of this kind.
    const fn auto_key(self) -> &'static str {
        match self {
            Self::Lib => "autolib",
            Self::Bin => "autobins",
            Self::Test => "autotests",
            Self::Bench => "autobenches",
            Self::Example => "autoexamples",
        }
    }

    /// The folder of a package where Cargo finds targets of this kind.
    pub(super) const fn folder(self) -> &'static str {
        match self {
            Self::Lib => "src",
            Self::Bin => "src/bin",
            Self::Test => "tests",
            Self::Bench => "benches",
            Self::Example => "examples",
        }
    }
}

/// One crate of a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Target {
    pub kind: Kind,
    /// The crate name, with `-` as `_`.
    pub name: String,
    /// The root file, relative to the project root.
    pub file: String,
    /// The number of the package in the list it was read from.
    pub package: usize,
}

/// The targets whose root file is one of `files`: every library first, in the order of the
/// packages, then the others by package and path, so the first crate that holds a file is always
/// the same. A file that is the root of two targets of a package is one crate.
pub(super) fn of(packages: &[Package], files: &BTreeSet<&str>) -> Vec<Target> {
    let mut libs = Vec::new();
    let mut others = Vec::new();
    for (number, package) in packages.iter().enumerate() {
        let manifest = Manifest { package, number, files };
        let lib = manifest.library();
        let mut taken: BTreeSet<String> = lib.iter().map(|target| target.file.clone()).collect();
        libs.extend(lib);
        let mut found: Vec<Target> = SEVERAL.iter().flat_map(|kind| manifest.of_kind(*kind)).filter(|target| taken.insert(target.file.clone())).collect();
        found.sort_by(|one, other| one.file.cmp(&other.file));
        others.extend(found);
    }
    libs.append(&mut others);
    libs
}

/// What the targets of one package are read from.
struct Manifest<'a> {
    package: &'a Package,
    number: usize,
    files: &'a BTreeSet<&'a str>,
}

impl Manifest<'_> {
    fn target(&self, kind: Kind, name: &str, file: String) -> Option<Target> {
        self.files.contains(file.as_str()).then(|| Target { kind, name: name.replace('-', "_"), file, package: self.number })
    }

    /// The path of the project that `relative` names from the folder of the package.
    fn path(&self, relative: &str) -> Option<String> {
        within(&self.package.directory, relative)
    }

    fn flag(&self, key: &str) -> Option<bool> {
        self.package.manifest.get("package")?.get(key)?.as_bool()
    }

    fn library(&self) -> Option<Target> {
        let declared = self.package.manifest.get(Kind::Lib.table());
        if declared.is_none() && self.flag(Kind::Lib.auto_key()) == Some(false) {
            return None;
        }
        let text = |key: &str| declared.and_then(|table| table.get(key)).and_then(toml::Value::as_str);
        let file = self.path(text("path").unwrap_or("src/lib.rs"))?;
        self.target(Kind::Lib, text("name").unwrap_or(&self.package.name), file)
    }

    /// The declared targets of `kind`, then the found ones that no declaration names.
    fn of_kind(&self, kind: Kind) -> Vec<Target> {
        let declared: Vec<&toml::Value> = self.package.manifest.get(kind.table()).and_then(toml::Value::as_array).into_iter().flatten().collect();
        let names: BTreeSet<&str> = declared.iter().filter_map(|entry| entry.get("name")?.as_str()).collect();
        let mut targets: Vec<Target> = declared.iter().filter_map(|entry| self.declared(kind, entry)).collect();
        // In the 2015 edition, declaring a target of a kind turns finding that kind off.
        let auto = self.flag(kind.auto_key()).unwrap_or_else(|| declared.is_empty() || !self.package.edition_2015);
        if auto {
            targets.extend(self.found(kind).into_iter().filter(|(name, _)| !names.contains(name.as_str())).filter_map(|(name, file)| self.target(kind, &name, file)));
        }
        targets
    }

    fn declared(&self, kind: Kind, entry: &toml::Value) -> Option<Target> {
        let name = entry.get("name")?.as_str()?;
        let file = match entry.get("path").and_then(toml::Value::as_str) {
            Some(path) => self.path(path)?,
            None => self.default_places(kind, name).into_iter().find(|place| self.files.contains(place.as_str()))?,
        };
        self.target(kind, name, file)
    }

    /// Where Cargo looks for the root of a target that declares no path.
    fn default_places(&self, kind: Kind, name: &str) -> Vec<String> {
        let main = (kind == Kind::Bin && self.is_package_name(name)).then(|| "src/main.rs".to_owned());
        let folder = kind.folder();
        main.into_iter().chain([format!("{folder}/{name}.rs"), format!("{folder}/{name}/main.rs")]).filter_map(|place| self.path(&place)).collect()
    }

    fn is_package_name(&self, name: &str) -> bool {
        self.package.name == name.replace('-', "_")
    }

    /// The name and root file of each target of `kind` that the files of the package show.
    fn found(&self, kind: Kind) -> Vec<(String, String)> {
        let mut found = Vec::new();
        if kind == Kind::Bin {
            let name = self.package.manifest.get("package").and_then(|p| p.get("name")).and_then(toml::Value::as_str).unwrap_or(&self.package.name);
            found.extend(self.path("src/main.rs").map(|file| (name.to_owned(), file)));
        }
        let Some(folder) = self.path(kind.folder()) else { return found };
        let prefix = format!("{folder}/");
        found.extend(self.files.iter().filter_map(|file| {
            let rest = file.strip_prefix(prefix.as_str())?;
            let name = match rest.split_once('/') {
                None => rest.strip_suffix(".rs")?,
                Some((name, "main.rs")) => name,
                Some(_) => return None,
            };
            Some((name.to_owned(), (*file).to_owned()))
        }));
        found
    }
}

#[cfg(test)]
mod tests;
