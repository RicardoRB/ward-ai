//! .NET projects, read from build files only; `dotnet` never runs. A solution (`.sln` or `.slnx`)
//! or a `.csproj` makes a C# project, and a solution owns the projects it lists.

use crate::domain::paths;
use crate::domain::project::{BuildTool, Framework, Language, Project};
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::HashSet;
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

mod build;

pub use build::{build_settings, owning_build};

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
        // A computed one is not the default that the file name gives.
        root_namespace: own.root_namespace.or_else(|| inherited.root_namespace.clone()).or_else(|| Some(default_root_namespace(file_name))).filter(|name| name != UNKNOWN),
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

/// What stands for a framework, a `LangVersion` or a `RootNamespace` that cannot be told: it has the form of a computed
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
    /// Whether it stands in a `PropertyGroup` outside every `Target`, so that it sets a property.
    property: bool,
    /// Whether it stands in a `Target`, which a build runs only when asked for it.
    in_target: bool,
    /// The conditions on it and on the elements around it, outermost first, each with the byte of
    /// its element.
    conditions: Vec<(usize, &'t str)>,
    /// The text up to the next tag, as written.
    raw: &'t str,
    /// The text up to the next tag, trimmed.
    value: &'t str,
}

/// The elements of `text`, which holds no comments.
fn elements(text: &str) -> Vec<Element<'_>> {
    // A quoted attribute value may hold `>`, and the attributes may stand on several lines.
    static TAGS: OnceLock<StdBuiltin> = OnceLock::new();
    let tags = TAGS.get_or_init(|| StdBuiltin::new(r#"<(?P<end>/?)(?P<name>[A-Za-z_][\w.:-]*)(?P<attributes>(?:\s+[\w.:-]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(?P<empty>/?)>(?P<value>[^<]*)"#));
    // For each open element: what it makes decide whether its content applies, its name and its condition.
    let mut open: Vec<Open<'_>> = Vec::new();
    let mut found = Vec::new();
    for tag in tags.captures_iter(text) {
        let part = |group: &str| tag.name(group).map_or("", |matched| matched.as_str());
        if !part("end").is_empty() {
            open.pop();
            continue;
        }
        let name = part("name");
        let written = tag.name("attributes").map_or("", |matched| matched.as_str());
        let own = attribute(written, "Condition").filter(|condition| !condition.is_empty()).map(|condition| (tag.get(0).map_or(0, |all| all.start()), condition));
        found.push(Element {
            name,
            condition: condition_of(&open, own.is_some()),
            inside: condition_of(&open, false),
            attributes: written,
            property: open.last().is_some_and(|parent| parent.name == "PropertyGroup") && !open.iter().any(|around| around.name == "Target"),
            in_target: open.iter().any(|around| around.name == "Target"),
            conditions: open.iter().filter_map(|around| around.condition).chain(own).collect(),
            raw: part("value"),
            value: part("value").trim(),
        });
        if part("empty").is_empty() {
            open.push(Open { decides: frame(name, own.is_some()), name, condition: own });
        }
    }
    found
}

/// An element that is not closed yet.
struct Open<'t> {
    decides: Condition,
    name: &'t str,
    condition: Option<(usize, &'t str)>,
}

/// What decides an element inside the elements `open`, which has a condition of its own when `own`.
fn condition_of(open: &[Open<'_>], own: bool) -> Condition {
    let around = |decides| open.iter().any(|element| element.decides == decides);
    if around(Condition::Chosen) {
        Condition::Chosen
    } else if own || around(Condition::Stated) {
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
    let written = |name: &str| -> Option<String> {
        let pattern = StdBuiltin::new(&format!(r"<{name}>\s*([^<]*?)\s*</{name}>"));
        pattern.captures(text).map(|found| found[1].to_owned()).filter(|value| !value.is_empty())
    };
    let property = |name: &str| written(name).filter(|value| !is_computed(value));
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
        root_namespace: written("RootNamespace").map(|value| if is_computed(&value) { UNKNOWN.to_owned() } else { value }),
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
    use std::collections::BTreeMap;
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
        let computed = "<Project><PropertyGroup><RootNamespace>$(Company).Shop</RootNamespace></PropertyGroup></Project>";
        assert_eq!(settings_of(Path::new("/r"), Path::new("/r"), &inherited, "Shop", computed).root_namespace, None);
        assert_eq!(settings_of(Path::new("/r"), Path::new("/r"), &read_settings(computed), "Shop", "<Project></Project>").root_namespace, None);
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

    /// The frameworks of each entry of a tree of `files`, by directory.
    fn built(name: &str, files: &[(&str, &str)]) -> BTreeMap<String, Vec<String>> {
        let root = tree(name, files);
        let found = build_settings(&root).into_iter().map(|project| (project.directory, project.target_frameworks)).collect();
        fs::remove_dir_all(&root).expect("clean up");
        found
    }

    fn targeting(moniker: &str, more: &str) -> String {
        project(&format!("{}{more}", property(&format!("<TargetFramework>{moniker}</TargetFramework>"))))
    }

    fn compiles(include: &str) -> String {
        format!("<ItemGroup><Compile Include=\"{include}\" /></ItemGroup>")
    }

    #[test]
    fn a_default_for_an_empty_property_applies_only_where_nothing_set_it() {
        let guarded = "<Project><PropertyGroup><TargetFramework Condition=\"'$(TargetFramework)' == ''\">net8.0</TargetFramework></PropertyGroup><PropertyGroup Condition=\"'$(LangVersion)' == ''\"><LangVersion>12</LangVersion></PropertyGroup></Project>";
        assert_eq!(read_tree("default", &[("Directory.Build.props", guarded), ("src/App/App.csproj", SDK)]), known(&["net8.0"], Some("12")));
        let after = targeting("net48", "<PropertyGroup><TargetFramework Condition=\"'$(TargetFramework)' == ''\">net8.0</TargetFramework></PropertyGroup>");
        assert_eq!(read_tree("set-before", &[("src/App/App.csproj", &after)]), known(&["net48"], None));
        let other = targeting("net48", "<PropertyGroup Condition=\"'$(Configuration)' == ''\"><TargetFramework>net8.0</TargetFramework></PropertyGroup>");
        assert_eq!(read_tree("other-condition", &[("src/App/App.csproj", &other)]), known(&[], None));
    }

    #[test]
    fn a_target_is_read_from_a_plain_property_and_only_from_a_property() {
        let named = props("<Modern>net8.0</Modern><Latest>12</Latest>");
        let app = project(&property("<TargetFrameworks>$(Modern);net9.0</TargetFrameworks><LangVersion>$(Latest)</LangVersion>"));
        assert_eq!(read_tree("named", &[("Directory.Build.props", &named), ("src/App/App.csproj", &app)]), known(&["net8.0", "net9.0"], Some("12")));
        let inside = targeting("net8.0", "<ItemGroup><ProjectReference Include=\"../B/B.csproj\"><TargetFramework>net48</TargetFramework></ProjectReference></ItemGroup><Target Name=\"T\"><PropertyGroup><TargetFramework>net48</TargetFramework></PropertyGroup></Target>");
        assert_eq!(read_tree("metadata", &[("src/App/App.csproj", &inside)]), known(&["net8.0"], None));
        assert_eq!(read_tree("spaces", &[("src/App/App.csproj", &targeting(" net8.0 ", ""))]), known(&[], None));
    }

    #[test]
    fn a_project_is_found_at_any_depth_and_in_a_folder_named_build() {
        let old = targeting("net48", "");
        let new = targeting("net8.0", "");
        let found = built("deep", &[("App.csproj", &new), ("a/b/c/d/e/Old.csproj", &old), ("build/Tool/Tool.csproj", &old)]);
        assert_eq!(found["a/b/c/d/e"], ["net48"]);
        assert_eq!(found["build/Tool"], ["net48"]);
    }

    #[test]
    fn a_link_from_a_shared_file_a_pattern_or_a_computed_path_reaches_the_sources() {
        let app = targeting("net8.0", "");
        let from_props = format!("<Project>{}</Project>", compiles("$(MSBuildThisFileDirectory)Common.cs"));
        let old = targeting("net48", "");
        let found = built("from-props", &[("old/Directory.Build.props", &from_props), ("old/Old.csproj", &old), ("App/App.csproj", &app)]);
        assert!(found.values().all(|targets| !targets.is_empty()), "{found:?}");
        let pattern = targeting("net48", &compiles("..\\**\\*.cs"));
        let found = built("pattern", &[("Old/Old.csproj", &pattern), ("App/App.csproj", &app)]);
        assert_eq!(found["App"], ["net48", "net8.0"]);
        let computed = targeting("net48", &compiles("$(Elsewhere)/Forms.cs"));
        let found = built("computed", &[("Old/Old.csproj", &computed), ("App/App.csproj", &app), ("App/Ui/Forms.cs", "")]);
        assert_eq!(found["App/Ui/Forms.cs"], Vec::<String>::new());
        assert_eq!(found["App"], ["net8.0"]);
    }

    #[test]
    fn an_include_that_cannot_be_computed_reaches_only_what_its_known_end_names() {
        let app = targeting("net8.0", "");
        let files = |include: &str| {
            let old = targeting("net48", &compiles(include));
            [("Old/Old.csproj".to_owned(), old), ("App/App.csproj".to_owned(), app.clone()), ("App/Gen/A.cs".to_owned(), String::new()), ("App/B.cs".to_owned(), String::new())]
        };
        let unknown = |name: &str, include: &str| {
            let files = files(include);
            let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
            built(name, &files).into_iter().filter(|(_, targets)| targets.is_empty()).map(|(path, _)| path).collect::<Vec<_>>()
        };
        assert_eq!(unknown("generated", "$(IntermediateOutputPath)Gen\\*.cs"), ["App/Gen/A.cs"]);
        assert_eq!(unknown("everything", "$(Shared)\\**\\*.cs"), Vec::<String>::new());
        let inside = targeting("net48", "<Target Name=\"T\"><ItemGroup><Compile Include=\"$(Out)B.cs\" /></ItemGroup></Target>");
        let found = built("in-target", &[("Old/Old.csproj", &inside), ("App/App.csproj", &app), ("App/B.cs", "")]);
        assert!(found.values().all(|targets| !targets.is_empty()), "{found:?}");
    }

    #[test]
    fn a_link_through_a_property_with_the_separators_of_windows_is_followed() {
        let old = targeting("net48", &format!("{}{}", property("<Src>..\\</Src>"), compiles("$(Src)App\\Forms.cs")));
        let found = built("separators", &[("Old/Old.csproj", &old), ("App/App.csproj", &targeting("net8.0", "")), ("App/Forms.cs", "")]);
        assert_eq!(found["App/Forms.cs"], ["net48", "net8.0"]);
    }

    #[test]
    fn a_step_up_in_the_known_end_of_an_include_is_resolved() {
        let includes = ["$(SolutionDir)..\\App\\Forms.cs", "$(SolutionDir)\\..\\App\\Forms.cs", "$(SolutionDir)..\\App\\*.cs", "$(X)\\Y\\..\\Forms.cs"];
        for (at, include) in includes.iter().enumerate() {
            let old = targeting("net48", &compiles(include));
            let found = built(&format!("step-{at}"), &[("Old/Old.csproj", &old), ("App/App.csproj", &targeting("net8.0", "")), ("App/Forms.cs", "")]);
            assert!(found["App/Forms.cs"].is_empty(), "{include}: {found:?}");
        }
    }
}
