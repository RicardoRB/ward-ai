//! The directories of the members a build declares, read from its files; no build tool runs.

use super::{cargo, dotnet, gradle, maven};
use std::fs;
use std::path::{Path, PathBuf};

/// The member directories of the build at `root`: the crates of a Cargo workspace, the modules of a
/// Maven or Gradle build and the projects of a .NET solution. `None` when the build has no member
/// model (or there is no build file), so the whole project counts.
pub fn build_members(root: &Path) -> Option<Vec<PathBuf>> {
    let found = if root.join(cargo::MANIFEST).is_file() {
        cargo::declared_members(root)
    } else if root.join("pom.xml").is_file() {
        maven::declared_modules(root)
    } else if gradle::has_build(root) || gradle::has_settings(root) {
        gradle::declared_modules(root)
    } else if has_dotnet_marker(root) {
        dotnet::declared_projects(root)
    } else {
        return None;
    };
    log::debug!("event=build-members members={}", found.len());
    (!found.is_empty()).then_some(found)
}

fn has_dotnet_marker(root: &Path) -> bool {
    fs::read_dir(root).is_ok_and(|entries| entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().into_owned();
        name.ends_with(".sln") || name.ends_with(".slnx") || name.ends_with(".csproj")
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("ward-members-{name}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        for (file, text) in files {
            let path = root.join(file);
            fs::create_dir_all(path.parent().expect("parent")).expect("dir");
            fs::write(path, text).expect("file");
        }
        root
    }

    fn relative(root: &Path, members: Option<Vec<PathBuf>>) -> Vec<String> {
        let mut found: Vec<String> = members.unwrap_or_default().iter().map(|dir| dir.strip_prefix(root).expect("below root").display().to_string().replace('\\', "/")).collect();
        found.sort();
        found
    }

    #[test]
    fn a_cargo_workspace_has_its_members_and_not_the_crate_outside_them() {
        let root = project("cargo", &[("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\nexclude = [\"crates/old\"]\n"), ("crates/a/Cargo.toml", "[package]\nname = \"a\"\n"), ("crates/old/Cargo.toml", ""), ("spike/Cargo.toml", "")]);
        assert_eq!(relative(&root, build_members(&root)), ["crates/a"]);
        let single = project("cargo-single", &[("Cargo.toml", "[package]\nname = \"solo\"\n")]);
        assert_eq!(relative(&single, build_members(&single)), [""]);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&single));
    }

    #[test]
    fn a_maven_build_has_its_modules_recursively() {
        let root = project("maven", &[("pom.xml", "<project><modules><module>core</module></modules></project>"), ("core/pom.xml", "<project><modules><module>deep</module></modules></project>"), ("core/deep/pom.xml", "<project/>"), ("other/pom.xml", "<project/>")]);
        assert_eq!(relative(&root, build_members(&root)), ["", "core", "core/deep"]);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
    }

    #[test]
    fn a_gradle_build_has_its_modules_with_a_script_and_a_dotnet_solution_its_projects() {
        let gradle = project("gradle", &[("settings.gradle", "include 'app'"), ("build.gradle", ""), ("app/build.gradle", ""), ("docs/readme.md", ""), ("buildSrc/build.gradle", "")]);
        assert_eq!(relative(&gradle, build_members(&gradle)), ["", "app"]);
        let dotnet = project("dotnet", &[("All.sln", "Project(\"{x}\") = \"A\", \"src\\A\\A.csproj\", \"{y}\""), ("src/A/A.csproj", ""), ("tools/T/T.csproj", "")]);
        assert_eq!(relative(&dotnet, build_members(&dotnet)), ["src/A"]);
        let loose = project("dotnet-loose", &[("T/T.csproj", ""), ("T.sln", "")]);
        assert!(build_members(&loose).is_some());
        let none = project("none", &[("a.py", "")]);
        assert_eq!(build_members(&none), None);
        for dir in [gradle, dotnet, loose, none] {
            crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(dir));
        }
    }
}
