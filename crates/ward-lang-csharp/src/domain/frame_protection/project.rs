//! The projects that a startup file's project is made of: its own, those it references and the
//! files it links, read from the `.csproj` files.

use super::xml::{Element, elements};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_engine::domain::rule::ProjectFiles;

/// The files of a project: the folders of its projects and the files it links from outside them.
#[derive(Debug, Default)]
pub struct Closure {
    pub folders: BTreeSet<String>,
    pub linked: BTreeSet<String>,
    /// Something the project files say cannot be followed.
    pub doubt: bool,
}

/// The `.csproj` files of each folder.
pub struct Projects<'a> {
    files: &'a ProjectFiles,
    by_folder: BTreeMap<&'a str, Vec<&'a str>>,
}

impl<'a> Projects<'a> {
    pub fn of(files: &'a ProjectFiles) -> Self {
        let mut by_folder: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for path in files.existing_paths().into_iter().filter(|p| p.ends_with(".csproj")) {
            by_folder.entry(parent(path)).or_default().push(path);
        }
        Self { files, by_folder }
    }

    /// The nearest folder above `path` that has a project file.
    fn folder_of<'p>(&self, path: &'p str) -> Option<&'p str> {
        std::iter::successors(Some(parent(path)), |folder| (!folder.is_empty()).then(|| parent(folder))).find(|folder| self.by_folder.contains_key(*folder))
    }

    /// The closure of the project that holds `startup`.
    pub fn closure(&self, startup: &str) -> Closure {
        let mut closure = Closure::default();
        let Some(folder) = self.folder_of(startup) else {
            closure.linked.insert(startup.to_owned());
            closure.doubt = true;
            return closure;
        };
        let mut pending: Vec<String> = self.by_folder[folder].iter().map(|p| (*p).to_owned()).collect();
        closure.doubt = pending.len() != 1;
        let mut seen = BTreeSet::new();
        while let Some(project) = pending.pop() {
            if seen.insert(project.clone()) {
                closure.folders.insert(parent(&project).to_owned());
                self.follow(&project, &mut closure, &mut pending);
            }
        }
        closure.doubt |= self.imported_elsewhere(&closure.folders);
        closure
    }

    /// Reads one project file.
    fn follow(&self, project: &str, closure: &mut Closure, pending: &mut Vec<String>) {
        let Some(text) = self.files.text(project) else {
            closure.doubt = true;
            return;
        };
        let folder = parent(project);
        for element in elements(text) {
            match element.name.as_str() {
                "Import" => closure.doubt = true,
                "ProjectReference" => self.reference(folder, &element, closure, pending),
                "Compile" => self.linked(folder, &element, closure),
                _ => {}
            }
        }
    }

    fn reference(&self, folder: &str, element: &Element, closure: &mut Closure, pending: &mut Vec<String>) {
        for include in includes(element) {
            match resolved(folder, include).filter(|path| path.ends_with(".csproj") && self.files.contains(path)) {
                Some(path) => pending.push(path),
                None => closure.doubt = true,
            }
        }
    }

    /// A `Compile` item of a file outside the project folder.
    fn linked(&self, folder: &str, element: &Element, closure: &mut Closure) {
        for include in includes(element) {
            match resolved(folder, include).filter(|path| self.files.contains(path)) {
                Some(path) => {
                    if !within(&path, folder) {
                        closure.linked.insert(path);
                    }
                }
                None => closure.doubt = true,
            }
        }
    }

    /// Whether a `Directory.Build.*` above a project adds projects or sources.
    fn imported_elsewhere(&self, folders: &BTreeSet<String>) -> bool {
        self.files.existing_paths().into_iter().any(|path| {
            let name = path.rsplit('/').next().unwrap_or(path);
            if !name.starts_with("Directory.Build.") || !folders.iter().any(|folder| within(folder, parent(path))) {
                return false;
            }
            self.files.text(path).is_none_or(|text| elements(text).iter().any(|e| matches!(e.name.as_str(), "ProjectReference" | "Compile" | "Import")))
        })
    }

    /// Whether `path` is a source of the closure.
    pub fn holds(&self, closure: &Closure, path: &str) -> bool {
        closure.linked.contains(path) || self.folder_of(path).is_some_and(|folder| closure.folders.contains(folder) && !is_output(path, folder))
    }
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn within(path: &str, folder: &str) -> bool {
    folder.is_empty() || path == folder || path.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
}

/// Whether `path` is under the `bin`, `obj` or `node_modules` folder of the project at `folder`.
fn is_output(path: &str, folder: &str) -> bool {
    let below = path.strip_prefix(folder).unwrap_or(path);
    let mut names = below.split('/').filter(|n| !n.is_empty());
    names.next_back();
    names.any(|name| matches!(name, "bin" | "obj" | "node_modules"))
}

/// The paths of the `Include` of an item.
fn includes(element: &Element) -> impl Iterator<Item = &str> {
    element.attributes.get("Include").into_iter().flat_map(|value| value.split(';')).map(str::trim).filter(|v| !v.is_empty())
}

/// The path of the project that `include`, written in the folder `folder`, names; none when it
/// holds a property, a wildcard or an item list, or leaves the project.
fn resolved(folder: &str, include: &str) -> Option<String> {
    if ["$(", "@(", "*", "?"].iter().any(|mark| include.contains(mark)) {
        return None;
    }
    let include = include.replace('\\', "/");
    if include.starts_with('/') || include.contains(':') {
        return None;
    }
    let mut names: Vec<&str> = folder.split('/').filter(|n| !n.is_empty()).collect();
    for name in include.split('/') {
        match name {
            "" | "." => {}
            ".." => {
                names.pop()?;
            }
            other => names.push(other),
        }
    }
    Some(names.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(texts: &[(&str, &str)], existing: &[&str]) -> ProjectFiles {
        ProjectFiles::with_existing(
            texts.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect(),
            existing.iter().map(|p| (*p).to_owned()).collect(),
        )
    }

    #[test]
    fn an_include_is_resolved_from_the_folder_of_the_project() {
        assert_eq!(resolved("src/Api", "..\\Lib\\Lib.csproj").as_deref(), Some("src/Lib/Lib.csproj"));
        assert_eq!(resolved("", "./A.csproj").as_deref(), Some("A.csproj"));
        assert_eq!(resolved("src", "..\\..\\Out.csproj"), None);
        assert_eq!(resolved("src", "$(Root)\\A.csproj"), None);
        assert_eq!(resolved("src", "..\\Shared\\*.cs"), None);
        assert_eq!(resolved("src", "C:\\A.csproj"), None);
    }

    #[test]
    fn the_closure_holds_referenced_projects_and_linked_files() {
        let api = "<Project><ItemGroup><ProjectReference Include=\"..\\Lib\\Lib.csproj\"/><Compile Include=\"..\\Shared\\X.cs\"/></ItemGroup></Project>";
        let files = files(&[("src/Api/Api.csproj", api), ("src/Lib/Lib.csproj", "<Project/>")], &["src/Shared/X.cs", "src/Lib/obj/G.cs", "src/Api/Program.cs"]);
        let projects = Projects::of(&files);
        let closure = projects.closure("src/Api/Program.cs");
        assert!(!closure.doubt, "{closure:?}");
        assert_eq!(closure.folders, ["src/Api", "src/Lib"].map(str::to_owned).into());
        assert!(projects.holds(&closure, "src/Shared/X.cs") && projects.holds(&closure, "src/Lib/Models/M.cs"));
        assert!(!projects.holds(&closure, "src/Lib/obj/G.cs") && !projects.holds(&closure, "src/Other/O.cs"));
    }

    #[test]
    fn what_cannot_be_followed_is_doubt() {
        let cases = [
            ("<Project><Import Project=\"x.props\"/></Project>", &[][..]),
            ("<Project><ItemGroup><ProjectReference Include=\"..\\Gone\\G.csproj\"/></ItemGroup></Project>", &[]),
            ("<Project><ItemGroup><ProjectReference Include=\"$(Dir)\\G.csproj\"/></ItemGroup></Project>", &[]),
            ("<Project/>", &["a/Two.csproj"]),
        ];
        for (text, extra) in cases {
            let files = files(&[("a/A.csproj", text)], extra);
            assert!(Projects::of(&files).closure("a/Program.cs").doubt, "{text}");
        }
        assert!(Projects::of(&ProjectFiles::empty()).closure("a/Program.cs").doubt);
        let props = files(&[("a/A.csproj", "<Project/>"), ("Directory.Build.props", "<Project><ItemGroup><Compile Include=\"x.cs\"/></ItemGroup></Project>")], &[]);
        assert!(Projects::of(&props).closure("a/Program.cs").doubt);
        let plain = files(&[("a/A.csproj", "<Project/>"), ("Directory.Build.props", "<Project><PropertyGroup/></Project>")], &[]);
        assert!(!Projects::of(&plain).closure("a/Program.cs").doubt);
    }
}
