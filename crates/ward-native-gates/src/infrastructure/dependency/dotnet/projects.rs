//! The `.csproj` files of a .NET project: the root's and those of the solution's members.

use crate::domain::path::normalized;
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static LISTED_PROJECT: LazyLock<StdBuiltin> = LazyLock::new(|| StdBuiltin::new(r#"(?i)["']([^"']+\.csproj)["']"#));

/// The project files, sorted by path.
pub fn project_files(root: &Path) -> Vec<PathBuf> {
    let root = normalized(&std::path::absolute(root).unwrap_or_else(|_| root.to_path_buf()));
    let mut directories: BTreeSet<PathBuf> = members(&root);
    directories.insert(root);
    directories.iter().flat_map(|directory| csproj_in(directory)).collect::<BTreeSet<PathBuf>>().into_iter().collect()
}

/// The folders of the projects a solution (`.sln`, `.slnx`) lists.
fn members(dir: &Path) -> BTreeSet<PathBuf> {
    let Ok(listed) = std::fs::read_dir(dir) else { return BTreeSet::new() };
    let solutions = listed.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|extension| extension == "sln" || extension == "slnx"));
    let mut members = BTreeSet::new();
    for solution in solutions {
        let Ok(text) = std::fs::read_to_string(&solution) else { return BTreeSet::new() };
        for listed in LISTED_PROJECT.captures_iter(&text) {
            let project = normalized(&dir.join(listed[1].replace('\\', "/")));
            members.extend(project.parent().map(Path::to_path_buf));
        }
    }
    members
}

fn csproj_in(directory: &Path) -> Vec<PathBuf> {
    let Ok(listed) = std::fs::read_dir(directory) else { return Vec::new() };
    listed.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| path.is_file() && path.file_name().is_some_and(|name| name.to_string_lossy().ends_with(".csproj"))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_patterns_compile() {
        assert!(LISTED_PROJECT.compiled());
    }
    use std::fs;

    #[test]
    fn the_root_and_the_solution_members_have_their_project_files() {
        let root = std::env::temp_dir().join(format!("ward-dotnet-projects-{}", std::process::id()));
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        fs::create_dir_all(root.join("src/Lib")).unwrap();
        fs::create_dir_all(root.join("src/Other")).unwrap();
        fs::write(root.join("App.csproj"), "").unwrap();
        fs::write(root.join("src/Lib/Lib.csproj"), "").unwrap();
        fs::write(root.join("src/Other/Other.csproj"), "").unwrap();
        fs::write(root.join("All.sln"), "Project(\"{X}\") = \"Lib\", \"src\\Lib\\Lib.CSPROJ\", \"{Y}\"\nProject = 'src/Gone/Gone.csproj'").unwrap();
        let found: Vec<String> = project_files(&root).iter().map(|file| file.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/")).collect();
        ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&root));
        assert_eq!(found, ["App.csproj", "src/Lib/Lib.csproj"]);
    }
}
