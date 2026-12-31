//! What each project below a root is built for: its target frameworks and `LangVersion`, from its
//! `.csproj` and the files around it, read in the order of the build, and the sources that other
//! projects link. Nothing is run; what the text alone does not settle is unknown.

use super::{
    Condition, Element, OWN_FRAMEWORKS, PROPS_FILE, TARGETS_FILE, UNKNOWN, addition, attribute,
    elements, is_computed, known_frameworks, nearest, project_files, uncommented,
};
use crate::domain::paths;
use crate::infrastructure::project::walk::skipped_output;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use ward_lang_csharp::domain::types::ProjectSettings;

/// What every project below `root` is built for, listed in a solution or not and however deep:
/// from its `.csproj` files and the `Directory.Build.props` and `Directory.Build.targets` above
/// them. What an import Ward does not read may set is unknown where the project does not write it.
pub fn build_settings(root: &Path) -> Vec<ProjectSettings> {
    let folders = project_folders(root);
    let mut linked = Linked::default();
    let mut found: Vec<ProjectSettings> = folders.iter().filter_map(|folder| folder_settings(root, folder, &mut linked)).collect();
    linked.add_to(root, &mut found);
    log::debug!("event=dotnet-build-settings projects={}", found.len());
    found
}

/// What the project that owns `file` (the one in the nearest folder above it, up to `root`) is
/// built for, as [`build_settings`] reads it; only the folders above the file are read.
pub fn owning_build(root: &Path, file: &str) -> Option<ProjectSettings> {
    let mut linked = Linked::default();
    root.join(file).parent()?.ancestors().take_while(|folder| folder.starts_with(root)).find_map(|folder| folder_settings(root, folder, &mut linked))
}

/// The folders below `root`, itself among them, that hold a `.csproj`, sorted.
fn project_folders(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut open = vec![root.to_path_buf()];
    while let Some(folder) = open.pop() {
        let Ok(entries) = fs::read_dir(&folder) else { continue };
        let mut holds_project = false;
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                if !skipped_output(&path) {
                    open.push(path);
                }
            } else {
                holds_project |= path.extension().is_some_and(|extension| extension == "csproj");
            }
        }
        if holds_project {
            found.push(folder);
        }
    }
    found.sort();
    found
}

/// The settings of the projects of `folder`, none when it has none. Two projects of one folder that
/// build the same files with other frameworks or another `LangVersion` give both.
fn folder_settings(root: &Path, folder: &Path, linked: &mut Linked) -> Option<ProjectSettings> {
    let texts = project_files(folder).into_iter().filter_map(|file| fs::read_to_string(file).ok());
    let mut all = Vec::new();
    for text in texts {
        let (settings, includes) = project_build(root, folder, &text)?;
        linked.note(root, folder, &settings, &includes);
        all.push(settings);
    }
    all.into_iter().reduce(together)
}

/// What the project `text` of `folder` is built for, reading what MSBuild reads in its order: the
/// nearest `Directory.Build.props`, the project, then the nearest `Directory.Build.targets`, each
/// with what it imports where it imports it; the last value written wins. Also what it compiles.
fn project_build(root: &Path, folder: &Path, text: &str) -> Option<(ProjectSettings, Vec<String>)> {
    let mut evaluation = Evaluation { folder, found: Properties::default(), includes: Vec::new() };
    let around = |name: &str| nearest(folder, name).and_then(|file| Some((fs::read_to_string(&file).ok()?, file.parent()?.to_path_buf())));
    if let Some((props, at)) = around(PROPS_FILE) {
        evaluation.read(&props, Place { at: &at, conditional: false, depth: 0 });
    }
    evaluation.read(text, Place { at: folder, conditional: false, depth: 0 });
    if let Some((targets, at)) = around(TARGETS_FILE) {
        evaluation.read(&targets, Place { at: &at, conditional: false, depth: 0 });
    }
    let directory = relative(root, folder)?;
    // MSBuild reads the items after all the properties.
    // A property may hold the separators of Windows.
    let includes = evaluation.includes.iter().map(|written| evaluation.found.resolved(written).replace('\\', "/")).collect();
    let settings = ProjectSettings { directory, target_frameworks: evaluation.found.frameworks(), lang_version: evaluation.found.language(), ..ProjectSettings::default() };
    Some((settings, includes))
}

fn relative(root: &Path, path: &Path) -> Option<String> {
    path.strip_prefix(root).ok().map(|path| path.to_string_lossy().replace('\\', "/"))
}

/// The settings of a folder whose projects are `first` and `other`.
fn together(mut first: ProjectSettings, other: ProjectSettings) -> ProjectSettings {
    if first.target_frameworks.is_empty() || other.target_frameworks.is_empty() {
        first.target_frameworks = Vec::new();
    } else {
        first.target_frameworks.extend(other.target_frameworks);
        first.target_frameworks.sort();
        first.target_frameworks.dedup();
    }
    if first.lang_version != other.lang_version {
        first.lang_version = Some(UNKNOWN.to_owned());
    }
    first
}

/// The sources that projects compile from outside their own folders.
#[derive(Default)]
struct Linked {
    /// A folder or file below the root, and what a project that compiles it is built for.
    sources: BTreeMap<String, Vec<ProjectSettings>>,
    /// What the known end of a path that Ward cannot compute may name, one part for each folder
    /// and the file, `*` for any characters and `**` for any folders.
    names: BTreeSet<Vec<String>>,
}

impl Linked {
    /// Notes what the project of `folder`, built as `linker`, compiles from elsewhere: each file,
    /// or for a pattern the folder before its first wildcard, and for a computed path the names it
    /// can have.
    fn note(&mut self, root: &Path, folder: &Path, linker: &ProjectSettings, includes: &[String]) {
        for path in includes.iter().flat_map(|list| list.split(';')).map(str::trim).filter(|path| !path.is_empty()) {
            if is_computed(path) {
                self.names.extend(known_end(path));
                continue;
            }
            let fixed: PathBuf = Path::new(path).components().take_while(|part| !part.as_os_str().to_string_lossy().contains('*')).collect();
            let source = paths::normalize(&folder.join(fixed));
            if let Some(below) = relative(&paths::normalize(root), &source).filter(|_| !source.starts_with(paths::normalize(folder))) {
                self.sources.entry(below).or_default().push(linker.clone());
            }
        }
    }

    /// Adds to `found` an entry for each linked source, built for what its own project and each
    /// project that links it are built for, and lowers the projects under it the same way; a file
    /// that only a computed path may name is built for what is not known.
    fn add_to(self, root: &Path, found: &mut Vec<ProjectSettings>) {
        for (source, linkers) in self.sources {
            for project in found.iter_mut().filter(|project| covers(&source, &project.directory)) {
                let directory = project.directory.clone();
                *project = linkers.iter().cloned().fold(project.clone(), together);
                project.directory = directory;
            }
            if found.iter().any(|project| project.directory == source) {
                continue;
            }
            let owner = found.iter().filter(|project| covers(&project.directory, &source)).max_by_key(|project| project.directory.len()).cloned();
            let Some(merged) = owner.into_iter().chain(linkers).reduce(together) else { continue };
            found.push(ProjectSettings { directory: source, ..merged });
        }
        if !self.names.is_empty() {
            for file in files_ending(root, &self.names) {
                found.retain(|project| project.directory != file);
                found.push(ProjectSettings { directory: file, ..ProjectSettings::default() });
            }
        }
    }
}

/// Whether the project in `directory` owns the source `path`.
fn covers(directory: &str, path: &str) -> bool {
    directory.is_empty() || directory == path || path.strip_prefix(directory).is_some_and(|rest| rest.starts_with('/'))
}

/// The parts of the path after its last computed one, when they name a folder or a file of C#
/// sources; none where only wildcards are known, which would name every file.
fn known_end(path: &str) -> Option<Vec<String>> {
    let end = path.rsplit_once(')').map_or(path, |(_, end)| end);
    let parts = without_steps(end);
    let named = |part: &String| !matches!(part.as_str(), "*" | "**" | "*.cs");
    (end.ends_with(".cs") && parts.iter().any(named)).then_some(parts)
}

/// The parts of `end` with `.` left out, and `..` with the part it leaves; a `..` that comes first
/// leaves a folder of the computed start, which no name is known for.
fn without_steps(end: &str) -> Vec<String> {
    let mut parts = Vec::new();
    for part in end.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other.to_owned()),
        }
    }
    parts
}

/// The files below `root` whose path ends as one of `names`.
fn files_ending(root: &Path, names: &BTreeSet<Vec<String>>) -> Vec<String> {
    let ends = |file: &str| {
        let parts: Vec<&str> = file.split('/').collect();
        names.iter().any(|name| (0..parts.len()).any(|from| matches(&parts[from..], name)))
    };
    let mut found = Vec::new();
    let mut open = vec![root.to_path_buf()];
    while let Some(folder) = open.pop() {
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                if !skipped_output(&path) {
                    open.push(path);
                }
            } else {
                found.extend(relative(root, &path).filter(|file| ends(file)));
            }
        }
    }
    found.sort();
    found
}

/// Whether the folders and the file of `parts` are those of `pattern`.
fn matches(parts: &[&str], pattern: &[String]) -> bool {
    match pattern.split_first() {
        None => parts.is_empty(),
        Some((first, rest)) if first == "**" => (0..=parts.len()).any(|skipped| matches(&parts[skipped..], rest)),
        Some((first, rest)) => parts.split_first().is_some_and(|(part, more)| matches_name(part, first) && matches(more, rest)),
    }
}

fn matches_name(name: &str, pattern: &str) -> bool {
    let Some((start, rest)) = pattern.split_once('*') else { return name == pattern };
    let Some(after) = name.strip_prefix(start) else { return false };
    (0..=after.len()).filter_map(|skipped| after.get(skipped..)).any(|tail| matches_name(tail, rest))
}

/// `path`, as written in a file of `at` that builds the project of `folder`, with the folders it names.
fn in_folders(path: &str, at: &Path, folder: &Path) -> String {
    path.replace("$(MSBuildThisFileDirectory)", &format!("{}/", at.display())).replace("$(MSBuildProjectDirectory)", &folder.display().to_string()).replace('\\', "/")
}

/// The properties that say what a project is built for, and those set to a plain value, which
/// they may name.
#[derive(Default)]
struct Properties {
    one: Option<String>,
    several: Option<String>,
    language: Option<String>,
    /// By lowercase name: the value, none where a condition or a computation decides it.
    plain: BTreeMap<String, Option<String>>,
}

/// What stands for a value that an import Ward does not read may have set; a later value of the
/// project replaces it.
const IMPORTED: &str = "$(imported)";

/// Whether an element applies, as far as the text settles it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Applies {
    Yes,
    No,
    Unknown,
}

impl Properties {
    /// The target frameworks; none when they cannot be told, also when both properties are set.
    fn frameworks(&self) -> Vec<String> {
        let written = match (&self.one, &self.several) {
            (Some(one), None) => one,
            (None, Some(several)) => several,
            _ => return Vec::new(),
        };
        known_frameworks(written.split(';').map(|part| part.trim().to_owned()).filter(|part| !part.is_empty()).collect())
    }

    fn language(&self) -> Option<String> {
        self.language.as_ref().map(|written| if written == IMPORTED { UNKNOWN.to_owned() } else { written.clone() })
    }

    /// `value` with the properties it names that have a plain value.
    fn resolved(&self, value: &str) -> String {
        let mut done = String::new();
        let mut rest = value;
        while let Some((before, after)) = rest.split_once("$(") {
            done.push_str(before);
            let found = after.split_once(')').and_then(|(name, tail)| Some((self.plain.get(&name.to_ascii_lowercase())?.as_deref()?, tail)));
            let Some((known, tail)) = found else {
                done.push_str("$(");
                rest = after;
                continue;
            };
            done.push_str(known);
            rest = tail;
        }
        done.push_str(rest);
        done
    }

    /// Whether `condition` holds, for the one form `'$(Name)' == ''` of the three properties that
    /// say what is built, at this point of the reading.
    fn holds(&self, condition: &str) -> Applies {
        let empty = condition.split_once("==").filter(|(_, right)| right.trim() == "''").and_then(|(left, _)| left.trim().strip_prefix("'$(")?.strip_suffix(")'"));
        let current = match empty.map(str::to_ascii_lowercase).as_deref() {
            Some("targetframework") => &self.one,
            Some("targetframeworks") => &self.several,
            Some("langversion") => &self.language,
            _ => return Applies::Unknown,
        };
        match current.as_deref() {
            None => Applies::Yes,
            Some(IMPORTED) => Applies::Unknown,
            Some(value) if is_computed(value) => Applies::Unknown,
            Some(_) => Applies::No,
        }
    }

    /// Takes the property `element`, which `applies` or may.
    fn take(&mut self, element: &Element<'_>, applies: Applies, chosen: bool) {
        let certain = applies == Applies::Yes;
        let value = if element.value.starts_with(OWN_FRAMEWORKS) { element.value.to_owned() } else { self.resolved(element.value) };
        let decided = |value: &str| {
            if !certain {
                return Some(UNKNOWN.to_owned());
            }
            (!value.is_empty()).then(|| value.to_owned())
        };
        let name = element.name.to_ascii_lowercase();
        match name.as_str() {
            // MSBuild keeps the spaces around a single framework, which then names none.
            "targetframework" => {
                self.one = if element.raw == element.value { decided(&value) } else { Some(UNKNOWN.to_owned()) };
                self.several.take_if(|several| several == IMPORTED);
            }
            "langversion" => self.language = decided(&value),
            "targetframeworks" => {
                self.several = match value.strip_prefix(OWN_FRAMEWORKS) {
                    Some(_) if !chosen => self.added(&value),
                    Some(_) => Some(UNKNOWN.to_owned()),
                    None => decided(&value),
                };
                self.one.take_if(|one| one == IMPORTED);
            }
            _ => {
                self.plain.insert(name, (certain && !is_computed(&value)).then_some(value));
            }
        }
    }

    /// `TargetFrameworks` after a value that adds literal targets to those written before it; with
    /// or without the addition the project has no target outside this list.
    fn added(&self, value: &str) -> Option<String> {
        let before = self.several.as_deref().filter(|before| !is_computed(before));
        match (before, addition(value)) {
            (Some(before), Some(more)) => Some(format!("{before}{more}")),
            _ => Some(UNKNOWN.to_owned()),
        }
    }

    /// What an import that Ward does not read may leave behind.
    fn unknown(&mut self) {
        let imported = || Some(IMPORTED.to_owned());
        (self.one, self.several, self.language) = (imported(), imported(), imported());
        self.plain.clear();
    }
}

/// Where the text being read stands.
#[derive(Clone, Copy)]
struct Place<'p> {
    /// The folder of its file.
    at: &'p Path,
    /// Whether a condition decides that it is read at all.
    conditional: bool,
    depth: usize,
}

/// The reading of the files that build the project of `folder`, in order.
struct Evaluation<'p> {
    folder: &'p Path,
    found: Properties,
    /// What the `Compile` items include, as written.
    includes: Vec<String>,
}

/// The files of the .NET toolset that projects import, which set no version of a project.
const TOOLSET: [&str; 5] = ["$(MSBuildToolsPath)", "$(MSBuildBinPath)", "$(MSBuildExtensionsPath", "$(VSToolsPath)", "$(MSBuildSDKsPath)"];

/// How many imports deep a file is read.
const IMPORT_DEPTH: usize = 4;

impl Evaluation<'_> {
    fn read(&mut self, text: &str, place: Place<'_>) {
        let uncommented = uncommented(text);
        // A condition is decided once, where its element opens.
        let mut decided: BTreeMap<usize, Applies> = BTreeMap::new();
        for element in elements(&uncommented) {
            if element.name.eq_ignore_ascii_case("Import") {
                self.import(&element, place);
            } else if element.name.eq_ignore_ascii_case("Compile") && !element.in_target {
                self.includes.extend(attribute(element.attributes, "Include").map(|written| in_folders(written, place.at, self.folder)));
            } else if element.property {
                self.property(&element, place, &mut decided);
            }
        }
    }

    fn property(&mut self, element: &Element<'_>, place: Place<'_>, decided: &mut BTreeMap<usize, Applies>) {
        let chosen = element.condition == Condition::Chosen;
        let mut applies = if place.conditional || chosen { Applies::Unknown } else { Applies::Yes };
        for &(at, condition) in &element.conditions {
            match *decided.entry(at).or_insert_with(|| self.found.holds(condition)) {
                Applies::No => return,
                Applies::Unknown => applies = Applies::Unknown,
                Applies::Yes => {}
            }
        }
        self.found.take(element, applies, place.conditional || chosen);
    }

    /// Reads what an `<Import>` takes in: nothing for the toolset, the next file above for one of
    /// the `Directory.Build` files, else the file it names. What cannot be followed may set anything.
    fn import(&mut self, element: &Element<'_>, place: Place<'_>) {
        let project = attribute(element.attributes, "Project").unwrap_or_default();
        let condition = attribute(element.attributes, "Condition").unwrap_or_default().trim();
        if attribute(element.attributes, "Sdk").is_some() || TOOLSET.iter().any(|prefix| project.contains(prefix)) {
            return;
        }
        let only_if_there = condition.strip_prefix("Exists('").and_then(|rest| rest.strip_suffix("')")).is_some_and(|path| !path.contains('\''));
        let conditional = place.conditional || element.inside != Condition::Always || !condition.is_empty() && !only_if_there;
        let surrounding = [PROPS_FILE, TARGETS_FILE].into_iter().find(|name| project.contains(name) && is_computed(project));
        let written = match surrounding {
            Some(name) => place.at.parent().and_then(|above| nearest(above, name)),
            None => Some(place.at.join(in_folders(&self.found.resolved(project), place.at, self.folder))),
        };
        let Some(file) = written else { return };
        let followed = !is_computed(&file.to_string_lossy()) && !file.to_string_lossy().contains('*') && place.depth < IMPORT_DEPTH;
        match fs::read_to_string(&file).ok().filter(|_| followed) {
            Some(text) => self.read(&text, Place { at: file.parent().unwrap_or(place.at), conditional, depth: place.depth + 1 }),
            // A build goes on without an optional file that is not there.
            None if followed && only_if_there && !file.exists() => {}
            None => self.found.unknown(),
        }
    }
}
