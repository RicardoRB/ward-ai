//! .NET projects, read from build files only; `dotnet` never runs. A solution (`.sln` or `.slnx`)
//! or a `.csproj` makes a C# project, and a solution owns the projects it lists.

use crate::domain::paths;
use crate::domain::project::{BuildTool, Framework, Language, Project};
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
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
/// props value; any other computed value counts as not written. The folders are relative to `root`.
pub fn project_settings(root: &Path) -> Vec<ProjectSettings> {
    let inherited = fs::read_to_string(root.join("Directory.Build.props")).map(|text| read_settings(&text)).unwrap_or_default();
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
    let mut names: Vec<PathBuf> = fs::read_dir(folder).ok()?.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|extension| extension == "csproj")).collect();
    names.sort();
    let first = names.first()?;
    Some((first.file_stem()?.to_string_lossy().into_owned(), fs::read_to_string(first).ok()?))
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

/// What stands for a framework or a `LangVersion` that cannot be told: it has the form of a computed
/// value, which every reader of these settings takes for unknown.
const UNKNOWN: &str = "$(unknown)";

/// An element of MSBuild text.
struct Element<'t> {
    name: &'t str,
    /// Whether a condition decides if it applies.
    conditional: bool,
    /// The text up to the next tag, trimmed.
    value: &'t str,
}

/// The elements of `text`, which holds no comments. A condition decides an element that has one, one
/// in a `PropertyGroup` that has one, and one inside `Choose`, `When` or `Otherwise`.
fn elements(text: &str) -> Vec<Element<'_>> {
    // A quoted attribute value may hold `>`, and the attributes may stand on several lines.
    let tags = StdBuiltin::new(r#"<(?P<end>/?)(?P<name>[A-Za-z_][\w.:-]*)(?P<attributes>(?:\s+[\w.:-]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(?P<empty>/?)>(?P<value>[^<]*)"#);
    // For each open element, whether a condition decides what is inside it.
    let mut open: Vec<bool> = Vec::new();
    let mut found = Vec::new();
    for tag in tags.captures_iter(text) {
        let part = |group: &str| tag.name(group).map_or("", |matched| matched.as_str());
        if !part("end").is_empty() {
            open.pop();
            continue;
        }
        let name = part("name");
        let own = has_condition(part("attributes"));
        found.push(Element { name, conditional: own || open.contains(&true), value: part("value").trim() });
        if part("empty").is_empty() {
            open.push(matches!(name, "Choose" | "When" | "Otherwise") || own && name == "PropertyGroup");
        }
    }
    found
}

/// Whether the attributes hold a `Condition` that is not empty; an empty one always holds.
fn has_condition(attributes: &str) -> bool {
    let attribute = StdBuiltin::new(r#"(?P<name>[\w.:-]+)\s*=\s*(?:"(?P<double>[^"]*)"|'(?P<single>[^']*)')"#);
    attribute.captures_iter(attributes).any(|found| &found["name"] == "Condition" && found.name("double").or_else(|| found.name("single")).is_some_and(|value| !value.as_str().is_empty()))
}

/// The value of the framework or `LangVersion` property `name`: unknown when a condition decides any
/// element of that name, else the first value written.
fn version_property(elements: &[Element<'_>], name: &str) -> Option<String> {
    let mut named = elements.iter().filter(|element| element.name == name);
    if named.clone().any(|element| element.conditional) {
        return Some(UNKNOWN.to_owned());
    }
    named.find(|element| !element.value.is_empty()).map(|element| element.value.to_owned())
}

/// `TargetFrameworks`, else `TargetFramework`; a condition on either makes both unknown.
fn written_frameworks(elements: &[Element<'_>]) -> Vec<String> {
    let (several, one) = (version_property(elements, "TargetFrameworks"), version_property(elements, "TargetFramework"));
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
    let uncommented = StdBuiltin::new(r"(?s)<!--.*?-->").replace_all(text, "");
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
}
