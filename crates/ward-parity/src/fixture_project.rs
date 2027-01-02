//! The project a fixture stands in, beyond the files of its rule folder: what the fixture tests of
//! a language crate give the engine and the CLI reads from files.

use std::fs;
use std::path::{Path, PathBuf};

const SWIFT_MANIFEST: &str = "// swift-tools-version:6.0\nimport PackageDescription\nlet package = Package(name: \"Fixture\")\n";

/// The rules whose advice ends at a version, with the last version they report for.
const UPPER_BOUNDS: [(&str, &str, &str); 4] = [
    ("java", "ima-inefficient-member-access", "10"),
    ("python", "future-required-type-annotation", "\"3.9\""),
    ("python", "future-rewritable-type-annotation", "\"3.9\""),
    ("python", "try-except-in-loop", "\"3.10\""),
];

/// The `[target-version]` line of a case: the CLI reports nothing of a rule with a version bound
/// when no version is known, and the fixture tests apply no bound. A version above every lower
/// bound, or the upper bound of a rule that has one.
pub fn target_version(language: &str, rule: &str) -> Option<String> {
    let bound = UPPER_BOUNDS
        .iter()
        .find(|(of, name, _)| *of == language && *name == rule)
        .map(|(_, _, version)| *version);
    let newest = match language {
        "java" | "csharp" | "typescript" | "javascript" => "99",
        "python" | "kotlin" | "swift" | "rust" => "\"99.0\"",
        _ => return None,
    };
    Some(format!("{language} = {}", bound.unwrap_or(newest)))
}

/// The files of a case's project.
pub struct Layout {
    /// The path of the fixture file in the project.
    pub unit: String,
    /// Files to copy: (relative path, source file).
    pub files: Vec<(String, PathBuf)>,
    /// Files to write: (relative path, text).
    pub generated: Vec<(String, String)>,
}

/// The project of the case `suffix` of the rule folder `dir`, whose fixture file is `unit`.
pub fn layout(language: &str, dir: &Path, suffix: &str, unit: String) -> Layout {
    let mut layout = Layout {
        unit,
        files: Vec::new(),
        generated: Vec::new(),
    };
    match language {
        "swift" => {
            layout
                .generated
                .push(("Package.swift".to_owned(), SWIFT_MANIFEST.to_owned()));
            add_sources(&dir.join("support"), "support", "swift", &mut layout.files);
        }
        "rust" => pin_toolchain(dir, &mut layout),
        "csharp" => csharp(dir, suffix, &mut layout),
        _ => {}
    }
    layout
}

/// `testdata/rules/rust/<rule>`, the folder of a Rust rule, is this many folders below the root.
const FOLDERS_BELOW_THE_REPOSITORY: usize = 4;

/// The compiler facts of Rust come from the toolchain of the folder, so a Rust project takes the
/// one the repository pins, which has the library sources. `dir` is
/// `<repository>/testdata/rules/rust/<rule>`.
fn pin_toolchain(dir: &Path, layout: &mut Layout) {
    let pin = dir.ancestors().nth(FOLDERS_BELOW_THE_REPOSITORY).map(|root| root.join("rust-toolchain.toml"));
    if let Some(pin) = pin.filter(|pin| pin.is_file()) {
        layout.files.push(("rust-toolchain.toml".to_owned(), pin));
    }
}

/// The files of `folder` with the extension, under `prefix`.
fn add_sources(folder: &Path, prefix: &str, extension: &str, files: &mut Vec<(String, PathBuf)>) {
    for path in fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()) {
        if path.extension().is_some_and(|e| e == extension)
            && let Some(name) = path.file_name()
        {
            files.push((format!("{prefix}/{}", name.to_string_lossy()), path));
        }
    }
}

/// Every file below `folder`, by its path in it.
fn below(folder: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        if entry.path().is_dir() {
            below(&entry.path(), &format!("{name}/"), files);
        } else {
            files.push((name, entry.path()));
        }
    }
}

/// The C# project of a case, as `ward-lang-csharp/tests/csharp_fixtures` builds it: the
/// `support<suffix>/` folder, which is the project when it has a `.csproj`, else the project that
/// `project<suffix>.txt`, `project.txt`, the name of the case or a `net8.txt` or `net10.txt`
/// describes.
fn csharp(dir: &Path, suffix: &str, layout: &mut Layout) {
    let support = format!("support{suffix}");
    let mut beside = Vec::new();
    below(&dir.join(&support), "", &mut beside);
    let written = [format!("project{suffix}.txt"), "project.txt".to_owned()]
        .iter()
        .find_map(|name| fs::read_to_string(dir.join(name)).ok());
    if let Some(folder) = written.as_deref().and_then(|text| value_of(text, "folder")) {
        layout.unit = format!("{folder}/{}", layout.unit);
    }
    if beside.iter().any(|(path, _)| path.ends_with(".csproj")) {
        layout.files.extend(beside);
        return;
    }
    add_sources(&dir.join(&support), &support, "cs", &mut layout.files);
    let executable = dir.join("exe.txt").is_file();
    let project = match written {
        Some(text) => Some(csproj(&text, executable)),
        None => framework(dir, suffix)
            .map(|moniker| csproj(&format!("target={moniker}"), executable)),
    };
    let Some(project) = project else { return };
    if project.resources {
        layout
            .generated
            .push(("Resources.resx".to_owned(), "<root/>\n".to_owned()));
    }
    layout.generated.push(("Fixture.csproj".to_owned(), project.text));
}

/// The value of the `key=value` line of `key`.
fn value_of<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .filter_map(|line| line.split_once('='))
        .find(|(name, _)| name.trim() == key)
        .map(|(_, value)| value.trim())
}

/// The framework a case names with a suffix such as `-net48`, or a marker file beside it.
fn framework(dir: &Path, suffix: &str) -> Option<&'static str> {
    ["net6.0", "net7.0", "net8.0", "net10.0", "net48"]
        .into_iter()
        .find(|moniker| suffix.ends_with(&format!("-{}", moniker.trim_end_matches(".0"))))
        .or_else(|| {
            [("net10.txt", "net10.0"), ("net8.txt", "net8.0")]
                .into_iter()
                .find(|(marker, _)| dir.join(marker).is_file())
                .map(|(_, moniker)| moniker)
        })
}

struct Csproj {
    text: String,
    /// Whether the project has resources, which the CLI sees by a `.resx` file.
    resources: bool,
}

/// The project file of the `key=value` lines of a fixture's project description.
fn csproj(description: &str, executable: bool) -> Csproj {
    let mut properties = vec![("ImplicitUsings".to_owned(), "enable".to_owned())];
    let mut items = String::new();
    let mut resources = false;
    for (key, value) in description.lines().filter_map(|line| line.split_once('=')) {
        let value = value.trim();
        match key.trim() {
            "target" => properties.push(("TargetFrameworks".to_owned(), value.replace(',', ";"))),
            "lang" => properties.push(("LangVersion".to_owned(), value.to_owned())),
            "nullable" => properties.push(("Nullable".to_owned(), value.to_owned())),
            "root" => properties.push(("RootNamespace".to_owned(), value.to_owned())),
            // A property of another property's value is one the program cannot know.
            "generate" if value == "unknown" => properties.push(("GenerateAssemblyInfo".to_owned(), "$(Unknown)".to_owned())),
            "generate" => properties.push(("GenerateAssemblyInfo".to_owned(), value.to_owned())),
            "neutral" => properties.push(("NeutralLanguage".to_owned(), "en".to_owned())),
            "resx" => resources = true,
            "attributes" => {
                for attribute in value.split(',') {
                    items.push_str(&format!("<AssemblyAttribute Include=\"{}\" />", attribute.trim()));
                }
            }
            _ => {}
        }
    }
    // Without a root the CLI takes the name of the project file, which the fixture tests do not
    // have.
    if !description.lines().any(|line| line.starts_with("root=")) {
        properties.push(("RootNamespace".to_owned(), "$(Unknown)".to_owned()));
    }
    if executable {
        properties.push(("OutputType".to_owned(), "Exe".to_owned()));
    }
    let properties: String = properties
        .iter()
        .map(|(name, value)| format!("<{name}>{value}</{name}>"))
        .collect();
    Csproj {
        text: format!(
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup>{properties}</PropertyGroup><ItemGroup>{items}</ItemGroup></Project>\n"
        ),
        resources,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_case_has_a_version_above_every_lower_bound_or_the_upper_bound_of_its_rule() {
        assert_eq!(target_version("java", "x").as_deref(), Some("java = 99"));
        assert_eq!(target_version("java", "ima-inefficient-member-access").as_deref(), Some("java = 10"));
        assert_eq!(target_version("python", "x").as_deref(), Some("python = \"99.0\""));
        assert_eq!(target_version("secrets", "x"), None);
    }

    #[test]
    fn a_csharp_project_file_says_what_the_description_says() {
        let project = csproj("target=net8.0,net48\nroot=App\ngenerate=unknown\nresx=yes\nattributes=A,B", true);
        for part in [
            "<TargetFrameworks>net8.0;net48</TargetFrameworks>",
            "<RootNamespace>App</RootNamespace>",
            "<GenerateAssemblyInfo>$(Unknown)</GenerateAssemblyInfo>",
            "<OutputType>Exe</OutputType>",
            "<AssemblyAttribute Include=\"B\" />",
        ] {
            assert!(project.text.contains(part), "{part}: {}", project.text);
        }
        assert!(project.resources);
        assert!(csproj("target=net8.0", false).text.contains("<RootNamespace>$(Unknown)</RootNamespace>"));
    }

    #[test]
    fn a_layout_adds_what_the_fixture_test_of_the_language_gives_the_engine() {
        let swift = layout("swift", Path::new("/nonexistent/rule"), "", "a.swift".to_owned());
        assert_eq!(swift.generated.first().map(|(name, _)| name.as_str()), Some("Package.swift"));
        let python = layout("python", Path::new("/nonexistent/rule"), "", "a.py".to_owned());
        assert!(python.generated.is_empty() && python.files.is_empty());
        let csharp = layout("csharp", Path::new("/nonexistent/rule"), "-net48", "A.cs".to_owned());
        assert!(csharp.generated.iter().any(|(name, text)| name == "Fixture.csproj" && text.contains("net48")));
    }
}
