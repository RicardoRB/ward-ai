//! The language version a source file targets, read from the build file of the project or member
//! that holds it (#1233). A build file nearer to the file wins; a folder without a version leaves
//! the question to the folder above, up to the project root.

use crate::domain::target_version::TargetVersions;
use regex::Regex;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::domain::rule::{rust_version, target_version};

/// The first C# version that `net5.0` and later targets compile with.
const CSHARP_FOR_NET5: u32 = 9;
const FIRST_NET: u32 = 5;
/// `netstandard2.1` and `netcoreapp3.x` compile with C# 8; older ones with C# 7.
const CSHARP_FOR_NETCOREAPP3: u32 = 8;
/// The first `netcoreapp` major version whose default is C# 8.
const FIRST_NETCOREAPP_WITH_CSHARP8: u32 = 3;
const CSHARP_FOR_OLDER: u32 = 7;

/// Reads the build files under the project root.
pub struct FileTargetVersions;

impl TargetVersions for FileTargetVersions {
    fn detect(&self, root: &Path, language: AnalysisLanguage, file: &str) -> Option<u32> {
        if language == AnalysisLanguage::Rust {
            return rust_version_of(root, file);
        }
        let mut dir = root.join(file).parent().map(Path::to_path_buf)?;
        loop {
            if let Some(version) = in_dir(&dir, language) {
                return Some(version);
            }
            if dir == root || !dir.starts_with(root) {
                return None;
            }
            dir = dir.parent()?.to_path_buf();
        }
    }
}

fn in_dir(dir: &Path, language: AnalysisLanguage) -> Option<u32> {
    let read = |name: &str| fs::read_to_string(dir.join(name)).ok();
    match language {
        AnalysisLanguage::Java => java_release(dir),
        AnalysisLanguage::Kotlin => ["build.gradle.kts", "build.gradle"].iter().find_map(|name| read(name)).and_then(|script| kotlin_language(&script)),
        AnalysisLanguage::Python => read("pyproject.toml").and_then(|text| python_lower_bound(&text)),
        AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript => read("package.json").and_then(|text| node_engine(&text)),
        AnalysisLanguage::CSharp => csharp_version(dir),
        AnalysisLanguage::Swift => read("Package.swift").and_then(|text| swift_tools(&text)),
        // A Rust package is not the folder of the file: see `rust_version_of`.
        AnalysisLanguage::Rust | AnalysisLanguage::OpenApi | AnalysisLanguage::Android => None,
    }
}

fn capture(pattern: &str, text: &str) -> Option<String> {
    Some(Regex::new(pattern).ok()?.captures(text)?[1].to_owned())
}

/// The Java release the project at `root` compiles for, from its `pom.xml`, else from its Gradle
/// build script; none when neither names one.
pub fn java_release(root: &Path) -> Option<u32> {
    let read = |name: &str| fs::read_to_string(root.join(name)).ok();
    if let Some(pom) = read("pom.xml") {
        return maven_release(&pom);
    }
    ["build.gradle.kts", "build.gradle"].iter().find_map(|name| read(name)).and_then(|script| gradle_release(&script))
}

/// The Java release of the first of `maven.compiler.release`, `maven.compiler.source` and
/// `java.version` the pom sets.
pub fn maven_release(pom: &str) -> Option<u32> {
    let named = ["maven.compiler.release", "maven.compiler.source", "kotlin.compiler.jvmTarget", "java.version"].iter().find_map(|name| {
        let value = Regex::new(&format!(r"<{}>\s*([^<]*?)\s*</{}>", regex::escape(name), regex::escape(name))).ok()?.captures(pom)?[1].to_owned();
        if value.starts_with("${") { None } else { java_feature(&value) }
    });
    named.or_else(|| compiler_plugin_release(pom))
}

/// The `<release>` or `<source>` the `maven-compiler-plugin` block of the pom sets.
fn compiler_plugin_release(pom: &str) -> Option<u32> {
    let block = pom.split("maven-compiler-plugin").nth(1)?.split("</plugin>").next()?;
    ["release", "source"].iter().find_map(|name| {
        let value = Regex::new(&format!(r"<{name}>\s*(\d[\d.]*)\s*</{name}>")).ok()?.captures(block)?[1].to_owned();
        java_feature(&value)
    })
}

/// The Java release of the first toolchain, `release`, or `sourceCompatibility` the script sets.
pub fn gradle_release(script: &str) -> Option<u32> {
    let patterns = [r"jvmToolchain\(\s*(\d+)\s*\)", r"JvmTarget\.JVM_(\d+(?:_\d+)?)", r#"jvmTarget\s*=\s*['"](\d[\d.]*)"#, r"JavaLanguageVersion\.of\(\s*(\d+)\s*\)", r"release(?:\.set\(\s*|\s*=\s*)(\d+)", r"sourceCompatibility\s*=?\s*JavaVersion\.VERSION_(\d+(?:_\d+)?)", r#"sourceCompatibility\s*=?\s*JavaVersion\.toVersion\(\s*['"]?([\d.]+)"#, r#"sourceCompatibility\s*=?\s*['"]?(\d[\d.]*)"#];
    patterns.iter().find_map(|pattern| Regex::new(pattern).ok()?.captures(script).map(|found| found[1].replace('_', "."))).and_then(|value| java_feature(&value))
}

fn java_feature(version: &str) -> Option<u32> {
    target_version::parse(AnalysisLanguage::Java, version)
}

/// The Kotlin language version a Gradle script declares.
pub fn kotlin_language(script: &str) -> Option<u32> {
    let value = capture(r"languageVersion(?:\.set\(\s*|\s*=\s*)KotlinVersion\.KOTLIN_(\d+_\d+)", script)
        .map(|found| found.replace('_', "."))
        .or_else(|| capture(r#"languageVersion(?:\.set\(\s*|\s*=\s*)['"](\d+\.\d+)"#, script))?;
    target_version::parse(AnalysisLanguage::Kotlin, &value)
}

/// The lowest Python the `requires-python` of a project, or the `python` of a Poetry project,
/// allows.
pub fn python_lower_bound(pyproject: &str) -> Option<u32> {
    let spec = capture(r#"(?m)^\s*requires-python\s*=\s*['"]([^'"]+)['"]"#, pyproject)
        .or_else(|| capture(r#"(?m)^\s*python\s*=\s*['"]([^'"]+)['"]"#, pyproject))?;
    let bound = capture(r"(?:>=|~=|==|\^|~|>)\s*(\d+(?:\.\d+)?)", &spec)?;
    target_version::parse(AnalysisLanguage::Python, &bound)
}

/// The major Node version the `engines.node` range of a `package.json` starts at.
pub fn node_engine(package: &str) -> Option<u32> {
    let json: serde_json::Value = serde_json::from_str(package).ok()?;
    let range = json.get("engines")?.get("node")?.as_str()?;
    let bound = capture(r"(?:^|[\s|])(?:>=|\^|~|=)?\s*v?(\d+)", range)?;
    target_version::parse(AnalysisLanguage::JavaScript, &bound)
}

/// The version of `// swift-tools-version: 5.9`.
pub fn swift_tools(manifest: &str) -> Option<u32> {
    let value = capture(r"swift-tools-version\s*:?\s*(\d+(?:\.\d+)?)", manifest)?;
    target_version::parse(AnalysisLanguage::Swift, &value)
}

/// The `rust-version` the package of `file` states, read from the manifests from its folder up to
/// `root`; none when it states none. An edition says nothing about it.
fn rust_version_of(root: &Path, file: &str) -> Option<u32> {
    let mut texts = BTreeMap::new();
    let mut folder = Path::new(file).parent();
    while let Some(dir) = folder {
        if let Ok(text) = fs::read_to_string(root.join(dir).join("Cargo.toml")) {
            let prefix: String = dir.components().map(|part| format!("{}/", part.as_os_str().to_string_lossy())).collect();
            texts.insert(format!("{prefix}Cargo.toml"), text);
        }
        folder = dir.parent();
    }
    let mut manifests = rust_version::parse(&texts);
    let named = rust_version::package_of(&manifests, file).and_then(|(directory, package)| rust_version::named_root(directory, package));
    if let Some(directory) = named
        && let Ok(text) = fs::read_to_string(root.join(&directory).join("Cargo.toml"))
    {
        let path = if directory.is_empty() { "Cargo.toml".to_owned() } else { format!("{directory}/Cargo.toml") };
        manifests.extend(rust_version::parse(&BTreeMap::from([(path, text)])));
    }
    rust_version::of_file(&manifests, file)
}

/// The C# language version of the project file of `dir`: its `LangVersion` when that is a number,
/// else the version its lowest target framework compiles with. A `Directory.Build.props` of the
/// folder fills what the project file leaves out.
fn csharp_version(dir: &Path) -> Option<u32> {
    let mut files: Vec<std::path::PathBuf> = fs::read_dir(dir).ok()?.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|extension| extension == "csproj")).collect();
    files.sort();
    files.push(dir.join("Directory.Build.props"));
    let texts: Vec<String> = files.iter().filter_map(|file| fs::read_to_string(file).ok()).collect();
    if texts.is_empty() {
        return None;
    }
    let property = |name: &str| texts.iter().find_map(|text| capture(&format!(r"<{name}>\s*([^<$]*?)\s*</{name}>"), text).filter(|value| !value.is_empty()));
    let frameworks: Vec<String> = property("TargetFrameworks").or_else(|| property("TargetFramework")).map(|list| list.split(';').map(|part| part.trim().to_owned()).collect()).unwrap_or_default();
    property("LangVersion").and_then(|value| target_version::parse(AnalysisLanguage::CSharp, &value)).or_else(|| default_for_frameworks(&frameworks))
}

/// The lowest C# version the target frameworks default to; none when one of them is unknown.
pub fn default_for_frameworks(frameworks: &[String]) -> Option<u32> {
    frameworks.iter().map(|framework| csharp_for_framework(framework)).collect::<Option<Vec<u32>>>()?.into_iter().min()
}

fn csharp_for_framework(framework: &str) -> Option<u32> {
    let lower = framework.to_ascii_lowercase();
    let numbers = |prefix: &str| -> Option<(u32, u32)> {
        let rest = lower.strip_prefix(prefix)?.split('-').next()?;
        let mut parts = rest.split('.');
        Some((parts.next()?.parse().ok()?, parts.next().and_then(|part| part.parse().ok()).unwrap_or(0)))
    };
    if let Some((major, _)) = numbers("netcoreapp") {
        return Some(if major >= FIRST_NETCOREAPP_WITH_CSHARP8 { CSHARP_FOR_NETCOREAPP3 } else { CSHARP_FOR_OLDER });
    }
    if let Some((major, minor)) = numbers("netstandard") {
        return Some(if major == 2 && minor == 1 { CSHARP_FOR_NETCOREAPP3 } else { CSHARP_FOR_OLDER });
    }
    if let Some((major, _)) = numbers("net").filter(|(major, _)| *major >= FIRST_NET && lower.contains('.')) {
        return Some(CSHARP_FOR_NET5 + major - FIRST_NET);
    }
    // net48, net472, net35: the .NET Framework, which compiles with C# 7.3 at most.
    (lower.starts_with("net") && lower["net".len()..].chars().take_while(char::is_ascii_digit).count() >= 2 && !lower.contains('.')).then_some(CSHARP_FOR_OLDER)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn project(label: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = fs::canonicalize(std::env::temp_dir()).expect("tmp").join(format!("ward-target-{label}-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).expect("a stale project folder is removed");
        }
        for (name, text) in files {
            let path = root.join(name);
            fs::create_dir_all(path.parent().expect("parent")).expect("dir");
            fs::write(path, text).expect("file");
        }
        root
    }

    fn detect(root: &Path, language: AnalysisLanguage, file: &str) -> Option<u32> {
        FileTargetVersions.detect(root, language, file)
    }

    #[test]
    fn the_release_comes_from_the_pom_else_from_the_gradle_script() {
        let root = std::env::temp_dir().join(format!("ward-java-release-{}", std::process::id()));
        fs::create_dir_all(&root).expect("dir");
        assert_eq!(java_release(&root), None);
        fs::write(root.join("build.gradle.kts"), "java { toolchain { languageVersion = JavaLanguageVersion.of(21) } }").expect("script");
        assert_eq!(java_release(&root), Some(21));
        fs::write(root.join("pom.xml"), "<properties><maven.compiler.release>17</maven.compiler.release></properties>").expect("pom");
        assert_eq!(java_release(&root), Some(17));
        fs::remove_dir_all(root).expect("the project folder is removed");
    }

    #[test]
    fn java_comes_from_maven_properties_the_compiler_plugin_and_gradle() {
        let root = project("java", &[
            ("maven/pom.xml", "<project><properties><maven.compiler.release>17</maven.compiler.release></properties></project>"),
            ("plugin/pom.xml", "<build><plugins><plugin><artifactId>maven-compiler-plugin</artifactId><configuration><release>11</release></configuration></plugin></plugins></build>"),
            ("gradle/build.gradle.kts", "java { toolchain { languageVersion.set(JavaLanguageVersion.of(21)) } }"),
            ("gradle-old/build.gradle", "sourceCompatibility = '1.8'"),
            ("bare/pom.xml", "<project/>"),
        ]);
        assert_eq!(detect(&root, AnalysisLanguage::Java, "maven/src/A.java"), Some(17));
        assert_eq!(detect(&root, AnalysisLanguage::Java, "plugin/src/A.java"), Some(11));
        assert_eq!(detect(&root, AnalysisLanguage::Java, "gradle/src/A.java"), Some(21));
        assert_eq!(detect(&root, AnalysisLanguage::Java, "gradle-old/src/A.java"), Some(8));
        assert_eq!(detect(&root, AnalysisLanguage::Java, "bare/src/A.java"), None);
        fs::remove_dir_all(root).expect("the project folder is removed");
    }

    #[test]
    fn kotlin_comes_from_the_language_version_and_the_jvm_target_feeds_java() {
        let root = project("kotlin", &[("a/build.gradle.kts", "kotlin { compilerOptions { languageVersion.set(KotlinVersion.KOTLIN_1_9); jvmTarget.set(JvmTarget.JVM_17) } }")]);
        assert_eq!(detect(&root, AnalysisLanguage::Kotlin, "a/src/A.kt"), Some(109));
        assert_eq!(detect(&root, AnalysisLanguage::Java, "a/src/A.java"), Some(17));
        fs::remove_dir_all(root).expect("the project folder is removed");
    }

    #[test]
    fn python_comes_from_the_lower_bound_of_requires_python() {
        assert_eq!(python_lower_bound("[project]\nrequires-python = \">=3.9,<4\"\n"), Some(309));
        assert_eq!(python_lower_bound("[project]\nrequires-python = \"~=3.10\"\n"), Some(310));
        assert_eq!(python_lower_bound("[tool.poetry.dependencies]\npython = \"^3.8\"\n"), Some(308));
        assert_eq!(python_lower_bound("[project]\nname = \"x\"\n"), None);
    }

    #[test]
    fn node_comes_from_the_engines_range() {
        assert_eq!(node_engine(r#"{"engines":{"node":">=18.12"}}"#), Some(18));
        assert_eq!(node_engine(r#"{"engines":{"node":"^20 || ^22"}}"#), Some(20));
        assert_eq!(node_engine(r#"{"engines":{"node":"18.x"}}"#), Some(18));
        assert_eq!(node_engine(r#"{"name":"x"}"#), None);
    }

    #[test]
    fn csharp_comes_from_lang_version_else_the_target_framework() {
        let root = project("csharp", &[
            ("a/A.csproj", "<Project><PropertyGroup><TargetFramework>net8.0</TargetFramework><LangVersion>8.0</LangVersion></PropertyGroup></Project>"),
            ("b/B.csproj", "<Project><PropertyGroup><TargetFramework>net6.0</TargetFramework></PropertyGroup></Project>"),
            ("c/C.csproj", "<Project><PropertyGroup><TargetFrameworks>net8.0;netstandard2.0</TargetFrameworks><LangVersion>latest</LangVersion></PropertyGroup></Project>"),
            ("d/D.csproj", "<Project><PropertyGroup><TargetFramework>net48</TargetFramework></PropertyGroup></Project>"),
            ("e/E.csproj", "<Project/>"),
            ("Directory.Build.props", "<Project><PropertyGroup><LangVersion>9.0</LangVersion></PropertyGroup></Project>"),
        ]);
        assert_eq!(detect(&root, AnalysisLanguage::CSharp, "a/X.cs"), Some(8));
        assert_eq!(detect(&root, AnalysisLanguage::CSharp, "b/X.cs"), Some(10));
        assert_eq!(detect(&root, AnalysisLanguage::CSharp, "c/X.cs"), Some(7));
        assert_eq!(detect(&root, AnalysisLanguage::CSharp, "d/X.cs"), Some(7));
        assert_eq!(detect(&root, AnalysisLanguage::CSharp, "e/X.cs"), Some(9), "the props file at the root is the next one up");
        assert_eq!(default_for_frameworks(&["net9.0".to_owned()]), Some(13));
        assert_eq!(default_for_frameworks(&["netcoreapp3.1".to_owned()]), Some(8));
        assert_eq!(default_for_frameworks(&["unknown".to_owned()]), None);
        fs::remove_dir_all(root).expect("the project folder is removed");
    }

    #[test]
    fn swift_comes_from_the_manifest() {
        assert_eq!(swift_tools("// swift-tools-version: 5.9\nimport PackageDescription"), Some(509));
        assert_eq!(swift_tools("// swift-tools-version:6.0\n"), Some(600));
    }

    #[test]
    fn rust_takes_the_version_of_the_package_and_never_of_its_edition() {
        let root = project("rust-packages", &[
            ("Cargo.toml", "[workspace]\n[workspace.package]\nrust-version = \"1.75\"\n"),
            ("inherits/Cargo.toml", "[package]\nname = \"a\"\nrust-version.workspace = true\n"),
            ("own/Cargo.toml", "[package]\nname = \"b\"\nrust-version = \"1.60.0\"\n"),
            ("silent/Cargo.toml", "[package]\nname = \"c\"\nedition = \"2018\"\n"),
        ]);
        let of = |file: &str| FileTargetVersions.detect(&root, AnalysisLanguage::Rust, file);
        assert_eq!(of("inherits/src/lib.rs"), Some(175));
        assert_eq!(of("own/src/deep/mod.rs"), Some(160));
        assert_eq!(of("silent/src/lib.rs"), None);
        assert_eq!(of("loose.rs"), None);
    }

    #[test]
    fn a_member_uses_its_own_build_file_and_inherits_from_above_when_it_has_none() {
        let root = project("members", &[
            ("pyproject.toml", "[project]\nrequires-python = \">=3.8\"\n"),
            ("old/pyproject.toml", "[project]\nrequires-python = \">=3.12\"\n"),
            ("old/pkg/mod.py", ""),
            ("plain/mod.py", ""),
        ]);
        assert_eq!(detect(&root, AnalysisLanguage::Python, "old/pkg/mod.py"), Some(312));
        assert_eq!(detect(&root, AnalysisLanguage::Python, "plain/mod.py"), Some(308));
        assert_eq!(detect(&root, AnalysisLanguage::Rust, "plain/mod.rs"), None);
        fs::remove_dir_all(root).expect("the project folder is removed");
    }

    #[test]
    fn only_netstandard_two_one_defaults_to_csharp_eight() {
        let default = |framework: &str| default_for_frameworks(&[framework.to_owned()]);
        assert_eq!(default("netstandard2.1"), Some(8));
        assert_eq!(default("netstandard2.0"), Some(7));
        assert_eq!(default("netstandard1.1"), Some(7), "the minor version alone does not raise the default");
        assert_eq!(default("netstandard3.1"), Some(7), "the major version alone does not raise the default");
    }

    #[test]
    fn a_framework_moniker_that_is_not_a_net_one_has_no_default() {
        let default = |framework: &str| default_for_frameworks(&[framework.to_owned()]);
        assert_eq!(default("net48"), Some(7));
        assert_eq!(default("xyz48"), None, "digits after another prefix are no .NET Framework");
        assert_eq!(default("net4"), None, "a single digit is no .NET Framework version");
    }

    #[test]
    fn the_search_for_a_build_file_stops_at_the_project_root() {
        let outer = project("outside", &[("pyproject.toml", "[project]\nrequires-python = \">=3.8\"\n"), ("inner/mod.py", "")]);
        assert_eq!(detect(&outer.join("inner"), AnalysisLanguage::Python, "mod.py"), None, "a build file above the root is not read");
        fs::remove_dir_all(outer).expect("the project folder is removed");
    }
}
