//! The sources of a revision or of the working tree: the modules of the build and the Java, Kotlin
//! and Rust files under their main source directories (`src` for a Cargo crate without a Maven or
//! Gradle build), and the C# projects (a directory with a `.csproj`) with the `.cs` files below them.

use crate::domain::api_compat::{
    CARGO_CHILDREN, CARGO_MANIFEST, RevisionReadError, cargo_members, main_roots, modules as listed_modules,
};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};

const POM: &str = "pom.xml";
const GRADLE_SCRIPTS: [&str; 2] = ["build.gradle.kts", "build.gradle"];
const GRADLE_SETTINGS: [&str; 2] = ["settings.gradle.kts", "settings.gradle"];
const JAVA: &str = ".java";
const KOTLIN: &str = ".kt";
const RUST: &str = ".rs";
const CARGO_SOURCES: &str = "src";
const CSHARP_PROJECT: &str = ".csproj";
const CSHARP: &str = ".cs";

/// The files of one tree, read through closures: a revision or the working tree.
pub(super) struct Tree<'a> {
    pub read: &'a dyn Fn(&str) -> Result<Option<String>, RevisionReadError>,
    pub files: &'a dyn Fn(&str) -> Vec<String>,
    /// ` at <ref>` or ` in the working tree`, for the messages.
    pub where_: String,
    /// Whether the project uses C#, so its projects are read too.
    pub csharp: bool,
}

/// The source units and the module directories of a tree.
pub(super) struct Sources {
    pub units: Vec<SourceUnit>,
    pub modules: Vec<String>,
}

fn join(directory: &str, name: &str) -> String {
    if directory.is_empty() { name.to_owned() } else { format!("{directory}/{name}") }
}

impl Tree<'_> {
    fn text(&self, path: &str) -> Result<Option<String>, String> {
        (self.read)(path).map_err(|failed| failed.0)
    }

    fn first(&self, directory: &str, names: &[&str]) -> Result<Option<String>, String> {
        for name in names {
            if let Some(text) = self.text(&join(directory, name))? {
                return Ok(Some(text));
            }
        }
        Ok(None)
    }

    fn has_build_file(&self, module: &str) -> Result<bool, String> {
        Ok(self.text(&join(module, POM))?.is_some()
            || self.first(module, &GRADLE_SCRIPTS)?.is_some()
            || self.text(&join(module, CARGO_MANIFEST))?.is_some())
    }

    /// Whether `dir` is a Cargo crate without a Maven or Gradle build.
    fn cargo_only(&self, dir: &str) -> Result<bool, String> {
        Ok(self.text(&join(dir, CARGO_MANIFEST))?.is_some()
            && self.text(&join(dir, POM))?.is_none()
            && self.first(dir, &GRADLE_SCRIPTS)?.is_none())
    }

    /// The workspace members `dir`'s `Cargo.toml` lists, with `parent/*` as each crate below
    /// `parent`.
    fn cargo_members(&self, dir: &str) -> Result<Vec<String>, String> {
        let Some(manifest) = self.text(&join(dir, CARGO_MANIFEST))? else {
            return Ok(Vec::new());
        };
        let suffix = format!("/{CARGO_MANIFEST}");
        let mut found = Vec::new();
        for member in cargo_members(&manifest) {
            let Some(parent) = member.strip_suffix(CARGO_CHILDREN) else {
                found.push(member);
                continue;
            };
            found.extend(
                (self.files)(&join(dir, parent))
                    .into_iter()
                    .filter_map(|file| file.strip_suffix(&suffix).filter(|name| !name.contains('/')).map(str::to_owned))
                    .map(|name| format!("{parent}/{name}")),
            );
        }
        Ok(found)
    }

    fn modules(&self) -> Result<Vec<String>, String> {
        let mut found = vec![String::new()];
        let mut pending = vec![String::new()];
        while !pending.is_empty() {
            let directory = pending.remove(0);
            let pom = self.text(&join(&directory, POM))?;
            let settings = self.first(&directory, &GRADLE_SETTINGS)?;
            let mut children = listed_modules(pom.as_deref(), settings.as_deref());
            children.extend(self.cargo_members(&directory)?);
            for child in children {
                let module = join(&directory, &child);
                if !found.contains(&module) && self.has_build_file(&module)? {
                    found.push(module.clone());
                    pending.push(module);
                }
            }
        }
        Ok(found)
    }

    fn source_files(&self, module: &str) -> Result<Vec<String>, String> {
        let pom = self.text(&join(module, POM))?;
        let gradle = self.first(module, &GRADLE_SCRIPTS)?;
        let roots =
            if self.cargo_only(module)? { vec![CARGO_SOURCES.to_owned()] } else { main_roots(pom.as_deref(), gradle.as_deref()) };
        let mut files = Vec::new();
        for root in roots {
            let directory = join(module, &root);
            files.extend(
                (self.files)(&directory)
                    .into_iter()
                    .filter(|file| [JAVA, KOTLIN, RUST].iter().any(|extension| file.ends_with(extension)))
                    .map(|file| format!("{directory}/{file}")),
            );
        }
        Ok(files)
    }

    pub(super) fn read_sources(&self) -> Result<Sources, String> {
        let mut modules = self.modules()?;
        let mut files = Vec::new();
        for module in &modules {
            files.extend(self.source_files(module)?);
        }
        if self.csharp {
            let (projects, sources) = csharp_sources(&(self.files)(""));
            modules.extend(projects.into_iter().filter(|project| !modules.contains(project)).collect::<Vec<_>>());
            files.extend(sources);
        }
        files.sort();
        files.dedup();
        let mut units = Vec::new();
        for path in files {
            let text = self
                .text(&path)?
                .ok_or_else(|| format!("Cannot read {path}{}.", self.where_))?;
            let language = language_of(&path);
            let unit = SourceUnit::new(path, language, text).map_err(|e| e.to_string())?;
            units.push(unit);
        }
        Ok(Sources { units, modules })
    }
}

/// The language of a source file by its extension; anything else is Java.
fn language_of(path: &str) -> AnalysisLanguage {
    if path.ends_with(KOTLIN) {
        AnalysisLanguage::Kotlin
    } else if path.ends_with(RUST) {
        AnalysisLanguage::Rust
    } else if path.ends_with(CSHARP) {
        AnalysisLanguage::CSharp
    } else {
        AnalysisLanguage::Java
    }
}

/// The C# project directories (`""` for the root) of a recursive listing, and the `.cs` files
/// below them outside the `bin` and `obj` build output.
fn csharp_sources(all: &[String]) -> (Vec<String>, Vec<String>) {
    let mut projects: Vec<String> = all
        .iter()
        .filter(|file| file.ends_with(CSHARP_PROJECT))
        .map(|file| file.rsplit_once('/').map_or_else(String::new, |(parent, _)| parent.to_owned()))
        .collect();
    projects.sort();
    projects.dedup();
    let sources = all
        .iter()
        .filter(|file| file.ends_with(CSHARP) && !is_build_output(file))
        .filter(|file| projects.iter().any(|project| project.is_empty() || file.starts_with(&format!("{project}/"))))
        .cloned()
        .collect();
    (projects, sources)
}

fn is_build_output(file: &str) -> bool {
    let rooted = format!("/{file}");
    rooted.contains("/bin/") || rooted.contains("/obj/")
}

#[cfg(test)]
mod tests {
    use super::{csharp_sources, language_of};
    use ward_analysis_api::domain::ir::AnalysisLanguage;

    #[test]
    fn a_source_file_is_read_with_the_language_of_its_extension() {
        assert_eq!(language_of("src/main/kotlin/p/A.kt"), AnalysisLanguage::Kotlin);
        assert_eq!(language_of("Lib/A.cs"), AnalysisLanguage::CSharp);
        assert_eq!(language_of("src/main/java/p/A.java"), AnalysisLanguage::Java);
    }

    #[test]
    fn csharp_projects_are_the_folders_of_csproj_files_without_their_build_output() {
        let all: Vec<String> = ["Lib/Lib.csproj", "Lib/A.cs", "Lib/obj/G.cs", "Lib/bin/B.cs", "Loose/C.cs", "App/App.csproj", "App/Sub/D.cs"]
            .map(str::to_owned)
            .to_vec();
        let (projects, sources) = csharp_sources(&all);
        assert_eq!(projects, ["App", "Lib"]);
        assert_eq!(sources, ["Lib/A.cs", "App/Sub/D.cs"]);
        let (root, files) = csharp_sources(&["Root.csproj".to_owned(), "X.cs".to_owned()]);
        assert_eq!((root, files), (vec![String::new()], vec!["X.cs".to_owned()]));
    }
}
