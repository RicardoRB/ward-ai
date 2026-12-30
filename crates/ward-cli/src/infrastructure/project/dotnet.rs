//! .NET projects, read from build files only; `dotnet` never runs. A solution (`.sln` or `.slnx`)
//! or a `.csproj` makes a C# project, and a solution owns the projects it lists.

use crate::domain::paths;
use crate::domain::project::{BuildTool, Framework, Language, Project};
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use ward_lang_csharp::domain::types::{ProjectFlag, ProjectFlags, ProjectSettings};

const SOLUTIONS: [&str; 2] = [".sln", ".slnx"];

fn is_solution(name: &str) -> bool {
    SOLUTIONS.iter().any(|extension| name.ends_with(extension))
}

/// The C# project at `dir`, whose entries are `names`, when it has a marker.
pub fn project_at(dir: &Path, names: &[String]) -> Option<Project> {
    names
        .iter()
        .any(|name| is_solution(name) || name.ends_with(".csproj"))
        .then(|| Project::new(dir.to_path_buf(), Language::CSharp, BuildTool::Dotnet, Framework::None))
}

/// Whether a solution in `aggregator` lists the project in `candidate`.
pub fn is_member(aggregator: &Path, candidate: &Path) -> bool {
    members(aggregator).contains(&paths::normalize(candidate))
}

/// The directories of the projects the solutions in `dir` list, else of every `.csproj` below it.
pub fn declared_projects(dir: &Path) -> Vec<PathBuf> {
    let mut listed: Vec<PathBuf> = members(dir).into_iter().collect();
    if listed.is_empty() {
        let has_project = |folder: &PathBuf| fs::read_dir(folder).is_ok_and(|entries| entries.flatten().any(|entry| entry.file_name().to_string_lossy().ends_with(".csproj")));
        listed = super::walk::directories_below(dir, super::walk::MAX_SEARCH_DEPTH).into_iter().filter(has_project).collect();
    }
    listed.sort();
    listed
}

/// The directories of the projects that the solutions in `dir` list.
fn members(dir: &Path) -> HashSet<PathBuf> {
    // A .sln writes the path as "..\A\A.csproj", a .slnx as Path="A/A.csproj".
    let listed = StdBuiltin::new(r#"(?i)["']([^"']+\.csproj)["']"#);
    let Ok(entries) = fs::read_dir(dir) else {
        return HashSet::new();
    };
    let solutions: Vec<PathBuf> = entries.flatten().filter(|entry| is_solution(&entry.file_name().to_string_lossy())).map(|entry| entry.path()).collect();
    let mut members = HashSet::new();
    for solution in solutions {
        let Ok(text) = fs::read_to_string(&solution) else {
            return HashSet::new();
        };
        for found in listed.captures_iter(&text) {
            let project = paths::normalize(&dir.join(found[1].replace('\\', "/")));
            members.extend(project.parent().map(Path::to_path_buf));
        }
    }
    members
}

/// What the `.csproj` files below `root`, and a `Directory.Build.props` in `root`, say about the
/// code: the target frameworks, the language version, the nullable context, the root namespace, the output
/// type and the implicit usings. Nothing is evaluated. A framework or `LangVersion` that MSBuild
/// computes (`$(...)`) or that a condition decides is an unknown one, neither the default nor the
/// props value; any other computed value counts as not written. A condition that only adds targets
/// is the exception (see `several_frameworks`). The folders are relative to `root`.
pub fn project_settings(root: &Path) -> Vec<ProjectSettings> {
    let inherited = fs::read_to_string(root.join(PROPS_FILE)).map(|text| read_settings(&text)).unwrap_or_default();
    let mut folders = declared_projects(root);
    folders.push(root.to_path_buf());
    folders.sort();
    folders.dedup();
    let found: Vec<ProjectSettings> = folders.iter().filter_map(|folder| project_file(folder).map(|(name, text)| settings_of(root, folder, &inherited, &name, &text))).collect();
    log::debug!("event=dotnet-project-settings projects={}", found.len());
    found
}

/// The name without the extension and the text of the first `.csproj` of `folder`.
fn project_file(folder: &Path) -> Option<(String, String)> {
    let files = project_files(folder);
    let first = files.first()?;
    Some((first.file_stem()?.to_string_lossy().into_owned(), fs::read_to_string(first).ok()?))
}

/// What every project below `root` is built for, listed in a solution or not: its target
/// frameworks and `LangVersion`, from its `.csproj` files and the `Directory.Build.props` and
/// `Directory.Build.targets` above them (see [`surroundings`]). What an import Ward does not read
/// may set is unknown where the project does not write it. Nothing is evaluated.
pub fn build_settings(root: &Path) -> Vec<ProjectSettings> {
    let mut folders = super::walk::directories_below(root, super::walk::MAX_SEARCH_DEPTH);
    folders.push(root.to_path_buf());
    folders.sort();
    folders.dedup();
    let mut found: Vec<ProjectSettings> = folders.iter().filter_map(|folder| folder_settings(root, folder)).collect();
    add_linked(root, &folders, &mut found);
    log::debug!("event=dotnet-build-settings projects={}", found.len());
    found
}

/// What the project that owns `file` (the one in the nearest folder above it, up to `root`) is
/// built for, as [`build_settings`] reads it; only the folders above the file are read.
pub fn owning_build(root: &Path, file: &str) -> Option<ProjectSettings> {
    root.join(file).parent()?.ancestors().take_while(|folder| folder.starts_with(root)).find_map(|folder| folder_settings(root, folder))
}

/// Adds, for each source folder or file that a project compiles from outside its own folder
/// (`<Compile Include="..\Shared\A.cs" />`), what both that project and the one that owns the
/// source are built for.
fn add_linked(root: &Path, folders: &[PathBuf], found: &mut Vec<ProjectSettings>) {
    let mut linked: BTreeMap<String, Vec<ProjectSettings>> = BTreeMap::new();
    for folder in folders {
        for text in project_files(folder).iter().filter_map(|file| fs::read_to_string(file).ok()) {
            let Some(linker) = project_build(root, folder, &text) else { continue };
            for source in linked_sources(root, folder, &text) {
                linked.entry(source).or_default().push(linker.clone());
            }
        }
    }
    for (source, linkers) in linked {
        let owner = found.iter().filter(|project| covers(&project.directory, &source)).max_by_key(|project| project.directory.len()).cloned();
        let mut all = owner.into_iter().chain(linkers);
        let Some(first) = all.next() else { continue };
        let merged = all.fold(first, together);
        found.retain(|project| project.directory != source);
        found.push(ProjectSettings { directory: source, ..merged });
    }
}

/// Whether the project in `directory` owns the source `path`.
fn covers(directory: &str, path: &str) -> bool {
    directory.is_empty() || directory == path || path.strip_prefix(directory).is_some_and(|rest| rest.starts_with('/'))
}

/// The sources below `root` and outside `folder` that the project `text` compiles: each file, or
/// for a pattern the folder before its first wildcard. A computed path is not followed.
fn linked_sources(root: &Path, folder: &Path, text: &str) -> Vec<String> {
    let uncommented = uncommented(text);
    let included = elements(&uncommented).into_iter().filter(|element| element.name.eq_ignore_ascii_case("Compile")).filter_map(|element| attribute(element.attributes, "Include"));
    let written: Vec<String> = included.flat_map(|list| list.split(';').map(|part| in_folders(part.trim(), folder, folder)).collect::<Vec<_>>()).collect();
    written
        .into_iter()
        .filter(|path| !path.is_empty() && !is_computed(path))
        .filter_map(|path| {
            let fixed: PathBuf = Path::new(&path).components().take_while(|part| !part.as_os_str().to_string_lossy().contains('*')).collect();
            let source = paths::normalize(&folder.join(fixed));
            let outside = !source.starts_with(paths::normalize(folder));
            outside.then(|| source.strip_prefix(paths::normalize(root)).ok().map(|path| path.to_string_lossy().replace('\\', "/"))).flatten()
        })
        .collect()
}

/// `path`, as written in a file of `at` that builds the project of `folder`, with the folders it names.
fn in_folders(path: &str, at: &Path, folder: &Path) -> String {
    path.replace("$(MSBuildThisFileDirectory)", &format!("{}/", at.display())).replace("$(MSBuildProjectDirectory)", &folder.display().to_string()).replace('\\', "/")
}

/// The settings of the projects of `folder`, none when it has none. Two projects of one folder that
/// build the same files with other frameworks or another `LangVersion` give both.
fn folder_settings(root: &Path, folder: &Path) -> Option<ProjectSettings> {
    let texts = project_files(folder).into_iter().filter_map(|file| fs::read_to_string(file).ok());
    let mut all = texts.filter_map(|text| project_build(root, folder, &text));
    let first = all.next()?;
    Some(all.fold(first, together))
}

/// What the project `text` of `folder` is built for, reading what MSBuild reads in its order: the
/// nearest `Directory.Build.props`, the project, then the nearest `Directory.Build.targets`, each
/// with what it imports where it imports it. The last value written wins.
fn project_build(root: &Path, folder: &Path, text: &str) -> Option<ProjectSettings> {
    let mut evaluation = Evaluation { folder, found: Properties::default() };
    let around = |name: &str| nearest(folder, name).and_then(|file| Some((fs::read_to_string(&file).ok()?, file.parent()?.to_path_buf())));
    if let Some((props, at)) = around(PROPS_FILE) {
        evaluation.read(&props, Place { at: &at, conditional: false, depth: 0 });
    }
    evaluation.read(text, Place { at: folder, conditional: false, depth: 0 });
    if let Some((targets, at)) = around(TARGETS_FILE) {
        evaluation.read(&targets, Place { at: &at, conditional: false, depth: 0 });
    }
    let directory = folder.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
    Some(ProjectSettings { directory, target_frameworks: evaluation.found.frameworks(), lang_version: evaluation.found.language(), ..ProjectSettings::default() })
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

/// The `.csproj` files of `folder`, sorted.
fn project_files(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|extension| extension == "csproj")).collect();
    files.sort();
    files
}

const PROPS_FILE: &str = "Directory.Build.props";
const TARGETS_FILE: &str = "Directory.Build.targets";

/// The file named `name` in `folder` or in the nearest folder above it; the search ends at the
/// folder of a repository.
fn nearest(folder: &Path, name: &str) -> Option<PathBuf> {
    for at in folder.ancestors() {
        let file = at.join(name);
        if file.is_file() {
            return Some(file);
        }
        if at.join(".git").exists() {
            break;
        }
    }
    None
}

/// What stands for a value that an import Ward does not read may have set; a later value of the
/// project replaces it.
const IMPORTED: &str = "$(imported)";

/// The properties that say what a project is built for, as far as they are read.
#[derive(Default)]
struct Properties {
    one: Option<String>,
    several: Option<String>,
    language: Option<String>,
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

    /// Takes the property `element`, which a condition around the file decides when `conditional`.
    fn take(&mut self, element: &Element<'_>, conditional: bool) {
        let certain = !conditional && element.condition == Condition::Always;
        let decided = |value: &str| {
            if !certain {
                return Some(UNKNOWN.to_owned());
            }
            (!value.is_empty()).then(|| value.to_owned())
        };
        if element.name.eq_ignore_ascii_case("TargetFramework") {
            self.one = decided(element.value);
            self.several.take_if(|several| several == IMPORTED);
        } else if element.name.eq_ignore_ascii_case("LangVersion") {
            self.language = decided(element.value);
        } else if element.name.eq_ignore_ascii_case("TargetFrameworks") {
            let chosen = conditional || element.condition == Condition::Chosen;
            self.several = match element.value.strip_prefix(OWN_FRAMEWORKS) {
                Some(_) if !chosen => self.added(element.value),
                Some(_) => Some(UNKNOWN.to_owned()),
                None => decided(element.value),
            };
            self.one.take_if(|one| one == IMPORTED);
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
    }
}

/// An `<Import>` element.
struct Import {
    project: String,
    /// Its `Condition`, empty for none.
    condition: String,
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
}

impl Evaluation<'_> {
    fn read(&mut self, text: &str, place: Place<'_>) {
        let uncommented = uncommented(text);
        for element in elements(&uncommented) {
            if element.name.eq_ignore_ascii_case("Import") {
                self.import(&element, place);
            } else {
                self.found.take(&element, place.conditional);
            }
        }
    }

    /// Reads what an `<Import>` takes in: nothing for the toolset, the next file above for one of
    /// the `Directory.Build` files, else the file it names. What cannot be followed may set anything.
    fn import(&mut self, element: &Element<'_>, place: Place<'_>) {
        let import = Import { project: attribute(element.attributes, "Project").unwrap_or_default().to_owned(), condition: attribute(element.attributes, "Condition").unwrap_or_default().trim().to_owned() };
        if attribute(element.attributes, "Sdk").is_some() || TOOLSET.iter().any(|prefix| import.project.contains(prefix)) {
            return;
        }
        let only_if_there = import.condition.strip_prefix("Exists('").and_then(|rest| rest.strip_suffix("')")).is_some_and(|path| !path.contains('\''));
        let conditional = place.conditional || element.inside != Condition::Always || !import.condition.is_empty() && !only_if_there;
        let surrounding = [PROPS_FILE, TARGETS_FILE].into_iter().find(|name| import.project.contains(name) && is_computed(&import.project));
        let written = match surrounding {
            Some(name) => place.at.parent().and_then(|above| nearest(above, name)),
            None => Some(place.at.join(in_folders(&import.project, place.at, self.folder))),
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

/// The files of the .NET toolset that projects import, which set no version of a project.
const TOOLSET: [&str; 5] = ["$(MSBuildToolsPath)", "$(MSBuildBinPath)", "$(MSBuildExtensionsPath", "$(VSToolsPath)", "$(MSBuildSDKsPath)"];

/// How many imports deep a file is read.
const IMPORT_DEPTH: usize = 4;

/// The value of the attribute `name` among those of an element.
fn attribute<'t>(written: &'t str, name: &str) -> Option<&'t str> {
    attributes().captures_iter(written).find(|found| &found["name"] == name).and_then(|found| found.name("double").or_else(|| found.name("single"))).map(|value| value.as_str())
}

/// The namespace MSBuild derives from a project file name: anything that is no part of an identifier becomes `_`.
fn default_root_namespace(file_name: &str) -> String {
    let clean: String = file_name.chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '.' { c } else { '_' }).collect();
    if clean.starts_with(|c: char| c.is_ascii_digit()) { format!("_{clean}") } else { clean }
}

fn settings_of(root: &Path, folder: &Path, inherited: &ProjectSettings, file_name: &str, text: &str) -> ProjectSettings {
    let own = read_settings(text);
    let sdk = StdBuiltin::new(r#"<Project[^>]*\sSdk\s*=\s*"([^"]+)""#).captures(text).map(|found| found[1].to_owned());
    let generate = generates_assembly_info(&own, inherited, text);
    let flags = merged_flags(&own, inherited, text, folder);
    let relative = folder.strip_prefix(root).map(|path| path.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    ProjectSettings {
        directory: relative,
        target_frameworks: known_frameworks(if own.target_frameworks.is_empty() { inherited.target_frameworks.clone() } else { own.target_frameworks }),
        lang_version: own.lang_version.or_else(|| inherited.lang_version.clone()),
        nullable: own.nullable.or_else(|| inherited.nullable.clone()),
        root_namespace: own.root_namespace.or_else(|| inherited.root_namespace.clone()).or_else(|| Some(default_root_namespace(file_name))),
        output_type: own.output_type.or_else(|| inherited.output_type.clone()),
        sdk,
        usings: own.usings,
        removed_usings: own.removed_usings,
        flags,
        generate_assembly_info: generate,
        assembly_attributes: own.assembly_attributes.into_iter().chain(inherited.assembly_attributes.iter().cloned()).collect(),
    }
}

/// How a value of `TargetFrameworks` starts that keeps the targets written before it.
const OWN_FRAMEWORKS: &str = "$(TargetFrameworks)";

/// What stands for a framework or a `LangVersion` that cannot be told: it has the form of a computed
/// value, which every reader of these settings takes for unknown.
const UNKNOWN: &str = "$(unknown)";

/// What decides whether an element applies.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Condition {
    /// Nothing: it always applies.
    Always,
    /// A `Condition` on it or on its `PropertyGroup`.
    Stated,
    /// A `Choose` around it.
    Chosen,
}

/// An element of MSBuild text.
struct Element<'t> {
    name: &'t str,
    condition: Condition,
    /// What the elements around it make decide it.
    inside: Condition,
    /// Its attributes, as written.
    attributes: &'t str,
    /// The text up to the next tag, trimmed.
    value: &'t str,
}

/// The elements of `text`, which holds no comments.
fn elements(text: &str) -> Vec<Element<'_>> {
    // A quoted attribute value may hold `>`, and the attributes may stand on several lines.
    static TAGS: OnceLock<StdBuiltin> = OnceLock::new();
    let tags = TAGS.get_or_init(|| StdBuiltin::new(r#"<(?P<end>/?)(?P<name>[A-Za-z_][\w.:-]*)(?P<attributes>(?:\s+[\w.:-]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(?P<empty>/?)>(?P<value>[^<]*)"#));
    // For each open element, what it makes decide whether its content applies.
    let mut open: Vec<Condition> = Vec::new();
    let mut found = Vec::new();
    for tag in tags.captures_iter(text) {
        let part = |group: &str| tag.name(group).map_or("", |matched| matched.as_str());
        if !part("end").is_empty() {
            open.pop();
            continue;
        }
        let name = part("name");
        let written = tag.name("attributes").map_or("", |matched| matched.as_str());
        let own = has_condition(written);
        found.push(Element { name, condition: condition_of(&open, own), inside: condition_of(&open, false), attributes: written, value: part("value").trim() });
        if part("empty").is_empty() {
            open.push(frame(name, own));
        }
    }
    found
}

/// What decides an element inside the elements `open`, which has a condition of its own when `own`.
fn condition_of(open: &[Condition], own: bool) -> Condition {
    if open.contains(&Condition::Chosen) {
        Condition::Chosen
    } else if own || open.contains(&Condition::Stated) {
        Condition::Stated
    } else {
        Condition::Always
    }
}

/// What the element `name` makes decide its content.
fn frame(name: &str, own: bool) -> Condition {
    match name {
        "Choose" | "When" | "Otherwise" => Condition::Chosen,
        "PropertyGroup" | "ImportGroup" if own => Condition::Stated,
        _ => Condition::Always,
    }
}

/// One attribute of an element: its name and its value in either quotes.
fn attributes() -> &'static StdBuiltin {
    static ATTRIBUTE: OnceLock<StdBuiltin> = OnceLock::new();
    ATTRIBUTE.get_or_init(|| StdBuiltin::new(r#"(?P<name>[\w.:-]+)\s*=\s*(?:"(?P<double>[^"]*)"|'(?P<single>[^']*)')"#))
}

/// `text` without its comments.
fn uncommented(text: &str) -> String {
    static COMMENT: OnceLock<StdBuiltin> = OnceLock::new();
    COMMENT.get_or_init(|| StdBuiltin::new(r"(?s)<!--.*?-->")).replace_all(text, "").into_owned()
}

/// Whether the attributes hold a `Condition` that is not empty; an empty one always holds.
fn has_condition(written: &str) -> bool {
    attributes().captures_iter(written).any(|found| &found["name"] == "Condition" && found.name("double").or_else(|| found.name("single")).is_some_and(|value| !value.as_str().is_empty()))
}

/// The value of the framework or `LangVersion` property `name`: unknown when a condition decides any
/// element of that name, else the first value written.
fn version_property(elements: &[Element<'_>], name: &str) -> Option<String> {
    let mut named = elements.iter().filter(|element| element.name == name);
    if named.clone().any(|element| element.condition != Condition::Always) {
        return Some(UNKNOWN.to_owned());
    }
    named.find(|element| !element.value.is_empty()).map(|element| element.value.to_owned())
}

/// The value of `TargetFrameworks`: the first one written where no condition decides any. Where one
/// does, it must only add targets, `$(TargetFrameworks);<literal>`, to a literal value that stands
/// before it; the targets are then all of both, whichever way the condition goes. Anything else,
/// and a value that adds to itself under no condition, is unknown.
fn several_frameworks(elements: &[Element<'_>]) -> Option<String> {
    let named: Vec<&Element<'_>> = elements.iter().filter(|element| element.name == "TargetFrameworks").collect();
    if named.iter().any(|element| element.condition == Condition::Chosen || element.condition == Condition::Always && element.value.contains(OWN_FRAMEWORKS)) {
        return Some(UNKNOWN.to_owned());
    }
    if named.iter().all(|element| element.condition == Condition::Always) {
        return version_property(elements, "TargetFrameworks");
    }
    Some(with_additions(&named).unwrap_or_else(|| UNKNOWN.to_owned()))
}

/// The literal values and what the conditions add to them; none when that is not all there is.
fn with_additions(named: &[&Element<'_>]) -> Option<String> {
    let (mut targets, mut added): (Vec<&str>, bool) = (Vec::new(), false);
    for element in named {
        if element.condition == Condition::Always {
            // A value after an addition replaces what was added.
            if added || is_computed(element.value) {
                return None;
            }
            if !element.value.is_empty() {
                targets.push(element.value);
            }
        } else {
            let more = addition(element.value)?;
            if targets.is_empty() {
                return None;
            }
            targets.push(more);
            added = true;
        }
    }
    Some(targets.join(";"))
}

/// The literal targets `value` adds to those written before it.
fn addition(value: &str) -> Option<&str> {
    let rest = value.strip_prefix(OWN_FRAMEWORKS)?.trim_start();
    ((rest.is_empty() || rest.starts_with(';')) && !is_computed(rest)).then_some(rest)
}

/// `TargetFrameworks`, else `TargetFramework`; an unknown one makes both unknown.
fn written_frameworks(elements: &[Element<'_>]) -> Vec<String> {
    let (several, one) = (several_frameworks(elements), version_property(elements, "TargetFramework"));
    let written = if one.as_deref() == Some(UNKNOWN) { one } else { several.or(one) };
    written.map(|value| value.split(';').map(|part| part.trim().to_owned()).filter(|part| !part.is_empty()).collect()).unwrap_or_default()
}

/// The frameworks, or none when MSBuild computes one of them.
fn known_frameworks(written: Vec<String>) -> Vec<String> {
    if written.iter().any(|framework| is_computed(framework)) { Vec::new() } else { written }
}

fn is_computed(value: &str) -> bool {
    value.contains("$(")
}

/// The flags of a project: its own `ImplicitUsings` when it writes one, else the inherited one; the internals and the
/// neutral language of either; the resources of its folder.
fn merged_flags(own: &ProjectSettings, inherited: &ProjectSettings, text: &str, folder: &Path) -> ProjectFlags {
    let implicit = if text.contains("<ImplicitUsings") { own.flags } else { inherited.flags };
    ProjectFlags::default()
        .with(ProjectFlag::ImplicitUsings, implicit.has(ProjectFlag::ImplicitUsings))
        .with(ProjectFlag::InternalsVisible, own.flags.has(ProjectFlag::InternalsVisible) || inherited.flags.has(ProjectFlag::InternalsVisible))
        .with(ProjectFlag::NeutralLanguage, own.flags.has(ProjectFlag::NeutralLanguage) || inherited.flags.has(ProjectFlag::NeutralLanguage))
        .with(ProjectFlag::HasResources, has_resources(folder))
}

/// Whether the build writes the assembly attributes: what the project (or the props file) says, else what its kind does.
fn generates_assembly_info(own: &ProjectSettings, inherited: &ProjectSettings, text: &str) -> Option<bool> {
    if text.contains("<GenerateAssemblyInfo") {
        return own.generate_assembly_info;
    }
    if let Some(inherited) = inherited.generate_assembly_info {
        return Some(inherited);
    }
    if StdBuiltin::new(r"<Project[^>]*\sSdk\s*=").is_match(text) {
        return Some(true);
    }
    (text.contains("Microsoft.CSharp.targets") && !text.contains("<Sdk ")).then_some(false)
}

/// Whether a `.resx` file is in the folder or below it, not counting the folders of other projects.
fn has_resources(folder: &Path) -> bool {
    let dirs = super::walk::directories_below(folder, super::walk::MAX_SEARCH_DEPTH);
    let others: Vec<&PathBuf> = dirs.iter().filter(|dir| dir.as_path() != folder && project_file(dir).is_some()).collect();
    dirs.iter()
        .filter(|dir| !others.iter().any(|other| dir.starts_with(other)))
        .any(|dir| fs::read_dir(dir).is_ok_and(|entries| entries.flatten().any(|entry| entry.file_name().to_string_lossy().ends_with(".resx"))))
}

/// The values the MSBuild text itself writes. The frameworks and the `LangVersion` keep a computed
/// text, or `UNKNOWN`, so that it wins over an inherited value as a written one does. A comment
/// holds none of these.
fn read_settings(text: &str) -> ProjectSettings {
    let property = |name: &str| -> Option<String> {
        let pattern = StdBuiltin::new(&format!(r"<{name}>\s*([^<]*?)\s*</{name}>"));
        pattern.captures(text).map(|found| found[1].to_owned()).filter(|value| !value.is_empty() && !is_computed(value))
    };
    let items = |attribute: &str| -> Vec<String> {
        let pattern = StdBuiltin::new(&format!(r#"<Using\s+{attribute}\s*=\s*"([^"]+)"\s*/?>"#));
        pattern.captures_iter(text).map(|found| found[1].to_owned()).collect()
    };
    let uncommented = uncommented(text);
    let versions = elements(&uncommented);
    ProjectSettings {
        target_frameworks: written_frameworks(&versions),
        lang_version: version_property(&versions, "LangVersion"),
        nullable: property("Nullable"),
        root_namespace: property("RootNamespace"),
        output_type: property("OutputType"),
        flags: ProjectFlags::default()
            .with(ProjectFlag::ImplicitUsings, property("ImplicitUsings").is_some_and(|value| matches!(value.to_ascii_lowercase().as_str(), "enable" | "true")))
            .with(ProjectFlag::InternalsVisible, text.contains("<InternalsVisibleTo"))
            .with(ProjectFlag::NeutralLanguage, text.contains("<NeutralLanguage")),
        usings: items("Include"),
        removed_usings: items("Remove"),
        generate_assembly_info: property("GenerateAssemblyInfo").and_then(|value| value.to_ascii_lowercase().parse().ok()),
        assembly_attributes: StdBuiltin::new(r#"<AssemblyAttribute\s+Include\s*=\s*"([^"]+)""#).captures_iter(text).map(|found| if found[1].contains("$(") { "*".to_owned() } else { found[1].to_owned() }).collect(),
        ..ProjectSettings::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_language_and_implicit_usings_are_read_from_the_project_text() {
        let text = r#"<Project Sdk="Microsoft.NET.Sdk.Web"><PropertyGroup><TargetFrameworks>net8.0;net48</TargetFrameworks><LangVersion>12</LangVersion><ImplicitUsings>enable</ImplicitUsings></PropertyGroup><ItemGroup><Using Include="My.Ns" /><Using Remove="System.Net.Http"/></ItemGroup></Project>"#;
        let found = settings_of(Path::new("/r"), Path::new("/r/src/App"), &ProjectSettings::default(), "My-App", text);
        assert_eq!(found.directory, "src/App");
        assert_eq!(found.target_frameworks, ["net8.0", "net48"]);
        assert_eq!(found.lang_version.as_deref(), Some("12"));
        assert_eq!(found.sdk.as_deref(), Some("Microsoft.NET.Sdk.Web"));
        assert!(found.flags.has(ProjectFlag::ImplicitUsings));
        assert_eq!(found.root_namespace.as_deref(), Some("My_App"), "the file name, made an identifier");
        assert_eq!((found.nullable, found.output_type), (None, None));
        assert_eq!((found.usings, found.removed_usings), (vec!["My.Ns".to_owned()], vec!["System.Net.Http".to_owned()]));
    }

    #[test]
    fn a_computed_value_is_not_read_and_the_props_file_gives_the_defaults() {
        let inherited = read_settings("<Project><PropertyGroup><TargetFramework>net6.0</TargetFramework><ImplicitUsings>true</ImplicitUsings></PropertyGroup></Project>");
        let own = settings_of(Path::new("/r"), Path::new("/r"), &inherited, "Shop", "<Project Sdk=\"Microsoft.NET.Sdk\"></Project>");
        assert_eq!((own.target_frameworks.clone(), own.flags.has(ProjectFlag::ImplicitUsings), own.directory.as_str()), (vec!["net6.0".to_owned()], true, ""));
        let computed = settings_of(Path::new("/r"), Path::new("/r"), &ProjectSettings::default(), "Shop", "<Project><PropertyGroup><TargetFramework>$(Tfm)</TargetFramework><ImplicitUsings>disable</ImplicitUsings></PropertyGroup></Project>");
        assert!(computed.target_frameworks.is_empty() && !computed.flags.has(ProjectFlag::ImplicitUsings));
    }

    #[test]
    fn a_computed_framework_or_language_version_is_unknown_and_takes_no_inherited_value() {
        let props = |properties: &str| read_settings(&format!("<Project><PropertyGroup>{properties}</PropertyGroup></Project>"));
        let of = |inherited: &ProjectSettings, properties: &str| settings_of(Path::new("/r"), Path::new("/r"), inherited, "Shop", &format!("<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup>{properties}</PropertyGroup></Project>"));
        let literal = props("<TargetFramework>net8.0</TargetFramework><LangVersion>12</LangVersion>");
        for computed in ["<TargetFramework>$(Tfm)</TargetFramework>", "<TargetFrameworks>$(Tfms)</TargetFrameworks><TargetFramework>net8.0</TargetFramework>", "<TargetFrameworks>net8.0;$(Extra)</TargetFrameworks>"] {
            assert!(of(&literal, computed).target_frameworks.is_empty(), "{computed}");
            assert!(of(&props(computed), "").target_frameworks.is_empty(), "props: {computed}");
            assert_eq!(of(&props(computed), "<TargetFramework>net9.0</TargetFramework>").target_frameworks, ["net9.0"], "a literal in the project wins");
        }
        for computed in ["$(Lang)", "12.$(Minor)"] {
            let written = format!("<LangVersion>{computed}</LangVersion>");
            assert_eq!(of(&literal, &written).lang_version.as_deref(), Some(computed));
            assert_eq!(of(&props(&written), "").lang_version.as_deref(), Some(computed));
            assert_eq!(of(&props(&written), "<LangVersion>11</LangVersion>").lang_version.as_deref(), Some("11"));
        }
        assert_eq!(of(&literal, "<TargetFramework></TargetFramework><LangVersion/>").lang_version.as_deref(), Some("12"), "an empty element is not written");
        assert_eq!(of(&props("<Nullable>enable</Nullable>"), "<Nullable>$(N)</Nullable>").nullable.as_deref(), Some("enable"));
    }

    const PROPS: &str = "<Project><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup></Project>";

    /// The frameworks and the `LangVersion` of an SDK project with `body`, under a root props file.
    fn versions(props: &str, body: &str) -> (Vec<String>, Option<String>) {
        let text = format!("<Project Sdk=\"Microsoft.NET.Sdk\">{body}</Project>");
        let found = settings_of(Path::new("/r"), Path::new("/r"), &read_settings(props), "Shop", &text);
        (found.target_frameworks, found.lang_version)
    }

    fn known(frameworks: &[&str], lang: Option<&str>) -> (Vec<String>, Option<String>) {
        (frameworks.iter().map(|framework| (*framework).to_owned()).collect(), lang.map(str::to_owned))
    }

    fn group(properties: &str) -> String {
        format!("<PropertyGroup>{properties}</PropertyGroup>")
    }

    #[test]
    fn a_version_under_a_condition_is_unknown() {
        let net8 = group("<TargetFramework>net8.0</TargetFramework>");
        let debug = "<LangVersion Condition=\"'$(Configuration)' == 'Debug'\">9</LangVersion>";
        assert_eq!(versions("", &group(&format!("<TargetFramework>net8.0</TargetFramework>{debug}"))), known(&["net8.0"], Some(UNKNOWN)));
        assert_eq!(versions(PROPS, &group("<TargetFramework Condition=\"'$(Legacy)' == 'true'\">net48</TargetFramework>")), known(&[], None));
        let preview = format!("{net8}<PropertyGroup Condition=\"'$(Preview)' == 'true'\"><LangVersion>14</LangVersion></PropertyGroup>");
        assert_eq!(versions("", &preview), known(&["net8.0"], Some(UNKNOWN)));
        assert_eq!(versions("", "<PropertyGroup Condition=\"'$(Modern)' == 'true'\"><TargetFramework>net10.0</TargetFramework></PropertyGroup>"), known(&[], None));
    }

    #[test]
    fn every_form_of_a_condition_is_read() {
        let forms = [
            "<PropertyGroup><LangVersion\n  Label=\"a\"\n  Condition=\"'$(A)' != ''\"\n>9</LangVersion></PropertyGroup>",
            "<PropertyGroup><LangVersion Condition='\"$(A)\" == \"\"'>9</LangVersion></PropertyGroup>",
            "<PropertyGroup Label=\"a\" Condition=\"$(A) > 1\"><LangVersion>9</LangVersion></PropertyGroup>",
            "<PropertyGroup><LangVersion Condition=\"$(A)\" /></PropertyGroup>",
            "<PropertyGroup><LangVersion Condition=\"$(A)\"></LangVersion></PropertyGroup>",
            "<PropertyGroup><LangVersion>12</LangVersion></PropertyGroup><PropertyGroup Condition=\"$(A)\"><LangVersion>9</LangVersion></PropertyGroup>",
            "<Choose><When Condition=\"$(A)\"><PropertyGroup><LangVersion>9</LangVersion></PropertyGroup></When></Choose>",
            "<Choose><When Condition=\"$(A)\" /><Otherwise><PropertyGroup><LangVersion>9</LangVersion></PropertyGroup></Otherwise></Choose>",
        ];
        for body in forms {
            assert_eq!(versions("", body).1.as_deref(), Some(UNKNOWN), "{body}");
        }
    }

    #[test]
    fn a_value_outside_every_condition_is_known() {
        let plain = "<PropertyGroup><TargetFramework Condition=\"\">net8.0</TargetFramework><LangVersion Label=\"Condition='x'\">12</LangVersion></PropertyGroup>";
        let after = "<PropertyGroup Condition=\"$(A) > 1\"><Nullable>enable</Nullable></PropertyGroup><PropertyGroup Condition=\"$(B)\" /><Choose><When Condition=\"$(C)\"></When></Choose><PropertyGroup><TargetFramework>net8.0</TargetFramework><LangVersion>12</LangVersion></PropertyGroup>";
        let commented = "<!-- <LangVersion Condition=\"$(A)\">9</LangVersion>\n<PropertyGroup Condition=\"$(B)\"> --><PropertyGroup><TargetFramework>net8.0</TargetFramework><!-- <LangVersion>9</LangVersion> --><LangVersion>12</LangVersion></PropertyGroup>";
        let items = "<ItemGroup Condition=\"$(A)\"><Using Include=\"My.Ns\" /></ItemGroup><PropertyGroup><TargetFramework>net8.0</TargetFramework><LangVersion>12</LangVersion></PropertyGroup>";
        for body in [plain, after, commented, items] {
            assert_eq!(versions("", body), known(&["net8.0"], Some("12")), "{body}");
        }
    }

    #[test]
    fn a_condition_on_either_framework_property_makes_the_frameworks_unknown() {
        for (plain, conditional) in [("TargetFramework", "TargetFrameworks"), ("TargetFrameworks", "TargetFramework")] {
            let body = group(&format!("<{plain}>net8.0</{plain}><{conditional} Condition=\"$(A)\">net9.0</{conditional}>"));
            assert_eq!(versions(PROPS, &body), known(&[], None), "{body}");
        }
    }

    #[test]
    fn a_condition_in_the_props_file_holds_for_a_project_that_writes_no_value() {
        let props = "<Project><PropertyGroup Condition=\"$(A)\"><TargetFramework>net10.0</TargetFramework><LangVersion>14</LangVersion><Nullable>enable</Nullable></PropertyGroup></Project>";
        assert_eq!(versions(props, ""), known(&[], Some(UNKNOWN)));
        let own = group("<TargetFramework>net8.0</TargetFramework><LangVersion>12</LangVersion>");
        assert_eq!(versions(props, &own), known(&["net8.0"], Some("12")));
        assert_eq!(read_settings(props).nullable.as_deref(), Some("enable"), "other settings are read as before");
    }

    const WHEN: &str = "Condition=\"$([MSBuild]::IsOSPlatform('windows'))\"";

    fn several(value: &str) -> String {
        format!("<TargetFrameworks>{value}</TargetFrameworks>")
    }

    fn adds(value: &str) -> String {
        format!("<TargetFrameworks {WHEN}>$(TargetFrameworks){value}</TargetFrameworks>")
    }

    #[test]
    fn a_condition_that_only_adds_targets_gives_all_of_them() {
        let base = several("net8.0;net9.0");
        let both = group(&format!("{base}{}{}", adds(";net10.0-windows"), adds(";net472")));
        assert_eq!(versions("", &both), known(&["net8.0", "net9.0", "net10.0-windows", "net472"], None));
        let grouped = format!("{}<PropertyGroup {WHEN}>{}</PropertyGroup>", group(&base), several("$(TargetFrameworks);net10.0"));
        assert_eq!(versions("", &grouped), known(&["net8.0", "net9.0", "net10.0"], None));
        let props = format!("<Project>{}</Project>", group(&format!("{base}{}", adds(";net10.0"))));
        assert_eq!(versions(&props, ""), known(&["net8.0", "net9.0", "net10.0"], None));
    }

    #[test]
    fn any_other_use_of_the_own_value_is_unknown() {
        let base = several("net8.0");
        let replaces = format!("<TargetFrameworks {WHEN}>net9.0</TargetFrameworks>");
        let bodies = [
            group(&adds(";net9.0")),
            group(&format!("{}{base}", adds(";net9.0"))),
            group(&format!("{base}{}{}", adds(";net9.0"), several("net10.0"))),
            group(&format!("{base}{replaces}")),
            group(&format!("{base}{}{replaces}", adds(";net9.0"))),
            group(&format!("{base}{}", adds(";$(Extra)"))),
            group(&format!("{base}{}", adds("-windows"))),
            group(&format!("{}{}", several("$(Base)"), adds(";net9.0"))),
            group(&format!("{base}{}", several("$(TargetFrameworks);net9.0"))),
            group(&format!("{base}{}<TargetFramework {WHEN}>net9.0</TargetFramework>", adds(";net9.0"))),
            format!("{}<Choose><When {WHEN}>{}</When></Choose>", group(&base), group(&several("$(TargetFrameworks);net9.0"))),
        ];
        for body in bodies {
            assert_eq!(versions("", &body), known(&[], None), "{body}");
        }
        let props = format!("<Project>{}</Project>", group(&base));
        assert_eq!(versions(&props, &group(&adds(";net9.0"))), known(&[], None), "the value before stands in another file");
    }

    #[test]
    fn the_nullable_context_the_root_namespace_and_the_output_type_are_read_and_inherited() {
        let inherited = read_settings("<Project><PropertyGroup><Nullable>enable</Nullable><OutputType>Library</OutputType></PropertyGroup></Project>");
        let plain = settings_of(Path::new("/r"), Path::new("/r"), &inherited, "2Shop", "<Project Sdk=\"Microsoft.NET.Sdk\"></Project>");
        assert_eq!((plain.nullable.as_deref(), plain.output_type.as_deref(), plain.root_namespace.as_deref()), (Some("enable"), Some("Library"), Some("_2Shop")));
        let own = "<Project><PropertyGroup><Nullable>disable</Nullable><OutputType>Exe</OutputType><RootNamespace>Acme.Shop</RootNamespace></PropertyGroup></Project>";
        let written = settings_of(Path::new("/r"), Path::new("/r"), &inherited, "Shop", own);
        assert_eq!((written.nullable.as_deref(), written.output_type.as_deref(), written.root_namespace.as_deref()), (Some("disable"), Some("Exe"), Some("Acme.Shop")));
    }
    #[test]
    fn the_assembly_attributes_the_build_writes_are_read_from_the_project_text() {
        let sdk = settings_of(Path::new("/r"), Path::new("/r"), &ProjectSettings::default(), "Shop", "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><NeutralLanguage>en</NeutralLanguage></PropertyGroup><ItemGroup><AssemblyAttribute Include=\"System.CLSCompliant\"><_Parameter1>true</_Parameter1></AssemblyAttribute></ItemGroup></Project>");
        assert_eq!((sdk.generate_assembly_info, sdk.flags.has(ProjectFlag::NeutralLanguage), sdk.assembly_attributes), (Some(true), true, vec!["System.CLSCompliant".to_owned()]));
        let off = settings_of(Path::new("/r"), Path::new("/r"), &ProjectSettings::default(), "Shop", "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><GenerateAssemblyInfo>false</GenerateAssemblyInfo></PropertyGroup></Project>");
        assert_eq!(off.generate_assembly_info, Some(false));
        let computed = settings_of(Path::new("/r"), Path::new("/r"), &ProjectSettings::default(), "Shop", "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><GenerateAssemblyInfo>$(Gen)</GenerateAssemblyInfo></PropertyGroup><ItemGroup><AssemblyAttribute Include=\"$(Name)\"/></ItemGroup></Project>");
        assert_eq!((computed.generate_assembly_info, computed.assembly_attributes), (None, vec!["*".to_owned()]));
        let classic = settings_of(Path::new("/r"), Path::new("/r"), &ProjectSettings::default(), "Shop", "<Project ToolsVersion=\"15.0\"><Import Project=\"$(MSBuildToolsPath)\\Microsoft.CSharp.targets\" /></Project>");
        assert_eq!(classic.generate_assembly_info, Some(false));
        let unknown = settings_of(Path::new("/r"), Path::new("/r"), &ProjectSettings::default(), "Shop", "<Project></Project>");
        assert_eq!(unknown.generate_assembly_info, None);
    }

    const SDK: &str = "<Project Sdk=\"Microsoft.NET.Sdk\"></Project>";

    /// A tree of `files` in a folder of its own, under a repository boundary.
    fn tree(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("ward-dotnet-{name}-{}", std::process::id()));
        fs::create_dir_all(root.join(".git")).expect("root");
        for (path, text) in files {
            let file = root.join(path);
            fs::create_dir_all(file.parent().expect("parent")).expect("folder");
            fs::write(file, text).expect("write");
        }
        root
    }

    /// The frameworks and the `LangVersion` the project in `src/App` of a tree of `files` is built for.
    fn read_tree(name: &str, files: &[(&str, &str)]) -> (Vec<String>, Option<String>) {
        let root = tree(name, files);
        let found = build_settings(&root).into_iter().find(|project| project.directory == "src/App").expect("the project");
        fs::remove_dir_all(&root).expect("clean up");
        (found.target_frameworks, found.lang_version)
    }

    fn props(properties: &str) -> String {
        format!("<Project><PropertyGroup>{properties}</PropertyGroup></Project>")
    }

    #[test]
    fn the_nearest_props_file_above_a_project_gives_its_defaults_and_the_outer_one_only_when_imported() {
        let outer = props("<TargetFramework>net48</TargetFramework><LangVersion>9</LangVersion>");
        let near = props("<TargetFramework>net8.0</TargetFramework>");
        let files = [("Directory.Build.props", outer.as_str()), ("src/Directory.Build.props", near.as_str()), ("src/App/App.csproj", SDK)];
        assert_eq!(read_tree("nearest", &files), known(&["net8.0"], None));
        let importing = "<Project><Import Project=\"$([MSBuild]::GetPathOfFileAbove('Directory.Build.props', '$(MSBuildThisFileDirectory)../'))\" /><PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup></Project>";
        let files = [("Directory.Build.props", outer.as_str()), ("src/Directory.Build.props", importing), ("src/App/App.csproj", SDK)];
        assert_eq!(read_tree("imported", &files), known(&["net8.0"], Some("9")));
    }

    #[test]
    fn a_targets_file_overrides_the_project() {
        let app = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net8.0</TargetFramework><LangVersion>12</LangVersion></PropertyGroup></Project>";
        let targets = props("<LangVersion>9</LangVersion>");
        assert_eq!(read_tree("targets", &[("Directory.Build.targets", &targets), ("src/App/App.csproj", app)]), known(&["net8.0"], Some("9")));
        let conditional = "<Project><PropertyGroup Condition=\"$(A)\"><TargetFramework>net48</TargetFramework></PropertyGroup></Project>";
        assert_eq!(read_tree("targets-condition", &[("Directory.Build.targets", conditional), ("src/App/App.csproj", app)]), known(&[], Some("12")));
    }

    #[test]
    fn an_import_is_read_where_it_stands_and_one_that_cannot_be_read_leaves_what_it_may_set_unknown() {
        let app = |import: &str| format!("<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net8.0</TargetFramework></PropertyGroup>{import}</Project>");
        let common = props("<LangVersion>9</LangVersion>");
        let harmless = props("<NoWarn>1</NoWarn>");
        let read = |name: &str, import: &str, shared: &str| read_tree(name, &[("build/Common.props", shared), ("src/App/App.csproj", &app(import))]);
        let literal = "<Import Project=\"..\\..\\build\\Common.props\" />";
        assert_eq!(read("sets", literal, &common), known(&["net8.0"], Some("9")));
        assert_eq!(read("harmless", literal, &harmless), known(&["net8.0"], None));
        assert_eq!(read("relative", "<Import Project=\"$(MSBuildThisFileDirectory)../../build/Common.props\" />", &harmless), known(&["net8.0"], None));
        assert_eq!(read("computed", "<Import Project=\"$(RepoRoot)Common.props\" />", &harmless), known(&[], Some(UNKNOWN)));
        assert_eq!(read("toolset", "<Import Project=\"$(MSBuildToolsPath)/Microsoft.CSharp.targets\" />", &harmless), known(&["net8.0"], None));
        assert_eq!(read("optional", "<Import Project=\"Local.props\" Condition=\"Exists('Local.props')\" />", &harmless), known(&["net8.0"], None));
    }

    fn project(body: &str) -> String {
        format!("<Project Sdk=\"Microsoft.NET.Sdk\">{body}</Project>")
    }

    fn property(properties: &str) -> String {
        format!("<PropertyGroup>{properties}</PropertyGroup>")
    }

    #[test]
    fn the_last_value_wins_and_an_import_overrides_what_stands_before_it_alone() {
        let twice = project(&property("<TargetFramework>net8.0</TargetFramework><TargetFramework>net48</TargetFramework><LangVersion>12</LangVersion><langversion>9</langversion>"));
        assert_eq!(read_tree("twice", &[("src/App/App.csproj", &twice)]), known(&["net48"], Some("9")));
        let shared = props("<TargetFramework>net48</TargetFramework><LangVersion>9</LangVersion>");
        let import = "<Import Project=\"../../build/Common.props\" />";
        let written = property("<TargetFramework>net8.0</TargetFramework><LangVersion>12</LangVersion>");
        let after = project(&format!("{written}{import}"));
        assert_eq!(read_tree("after", &[("build/Common.props", &shared), ("src/App/App.csproj", &after)]), known(&["net48"], Some("9")));
        let before = project(&format!("{import}{written}"));
        assert_eq!(read_tree("before", &[("build/Common.props", &shared), ("src/App/App.csproj", &before)]), known(&["net8.0"], Some("12")));
        let unread = project(&format!("<Import Project=\"$(Root)Common.props\" />{}", property("<TargetFramework>net8.0</TargetFramework>")));
        assert_eq!(read_tree("unread-before", &[("src/App/App.csproj", &unread)]), known(&["net8.0"], Some(UNKNOWN)));
    }

    #[test]
    fn a_project_that_sets_both_framework_properties_has_no_known_target() {
        let both = project(&property("<TargetFramework>net8.0</TargetFramework><TargetFrameworks>net8.0;net48</TargetFrameworks>"));
        assert_eq!(read_tree("both", &[("src/App/App.csproj", &both)]), known(&[], None));
    }

    #[test]
    fn a_source_that_another_project_links_is_built_for_the_targets_of_both() {
        let of = |moniker: &str, items: &str| project(&format!("{}<ItemGroup>{items}</ItemGroup>", property(&format!("<TargetFramework>{moniker}</TargetFramework>"))));
        let files = [("src/App/App.csproj", of("net8.0", "")), ("src/Old/Old.csproj", of("net48", "<Compile Include=\"..\\App\\Shared\\*.cs\" />"))];
        let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (*path, text.as_str())).collect();
        let root = tree("linked", &files);
        let found: Vec<(String, Vec<String>)> = build_settings(&root).into_iter().map(|project| (project.directory, project.target_frameworks)).collect();
        fs::remove_dir_all(&root).expect("clean up");
        assert!(found.contains(&("src/App/Shared".to_owned(), vec!["net48".to_owned(), "net8.0".to_owned()])), "{found:?}");
    }

    #[test]
    fn two_projects_in_a_folder_build_for_both_their_targets() {
        let of = |moniker: &str| format!("<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>{moniker}</TargetFramework></PropertyGroup></Project>");
        let (old, new) = (of("net48"), of("net8.0"));
        assert_eq!(read_tree("two", &[("src/App/A.csproj", &new), ("src/App/B.csproj", &old)]), known(&["net48", "net8.0"], None));
    }

    #[test]
    fn a_project_that_no_solution_lists_gives_its_targets_and_leaves_the_settings_as_they_were() {
        let listed = "<Solution><Project Path=\"src/Other/Other.csproj\" /></Solution>";
        let app = "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net48</TargetFramework></PropertyGroup></Project>";
        let files = [("All.slnx", listed), ("src/Other/Other.csproj", SDK), ("src/App/App.csproj", app)];
        assert_eq!(read_tree("unlisted", &files), known(&["net48"], None));
        let root = tree("unlisted-settings", &files);
        let settings: Vec<String> = project_settings(&root).into_iter().map(|project| project.directory).collect();
        fs::remove_dir_all(&root).expect("clean up");
        assert_eq!(settings, ["src/Other"]);
    }
}
