//! What a project file says about the code it builds: the frameworks it targets, the language
//! version and the implicit usings its SDK adds.

use super::bcl::Framework;
use ward_analysis_api::domain::types::ProjectProperties;

/// A yes-or-no fact a project file gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectFlag {
    /// `ImplicitUsings` is `enable` or `true`.
    ImplicitUsings = 1,
    /// The project file has an `<InternalsVisibleTo Include=...>` item.
    InternalsVisible = 2,
    /// The project sets `NeutralLanguage`, which the build turns into `NeutralResourcesLanguage`.
    NeutralLanguage = 4,
    /// The project has `.resx` resource files.
    HasResources = 8,
}

/// The set of flags a project has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ProjectFlags(u8);

impl ProjectFlags {
    /// The set with `flag` added when `on` holds.
    #[must_use]
    pub const fn with(self, flag: ProjectFlag, on: bool) -> Self {
        if on { Self(self.0 | flag as u8) } else { self }
    }

    /// Whether `flag` is in the set.
    #[must_use]
    pub const fn has(self, flag: ProjectFlag) -> bool {
        self.0 & flag as u8 != 0
    }
}

/// The settings of one project, read from its `.csproj`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProjectSettings {
    /// The folder of the project relative to the analysed root, with `/`; empty for the root.
    pub directory: String,
    /// The `TargetFramework` or `TargetFrameworks` monikers; none when the project writes none or
    /// they are not known: MSBuild computes them or a condition decides them. Where a condition only
    /// adds targets, they are all those it may give.
    pub target_frameworks: Vec<String>,
    /// The `LangVersion`, as written. One that is not known holds `$(`: the computed text, or
    /// `$(unknown)` where a condition decides it. None when the project writes none.
    pub lang_version: Option<String>,
    /// The `Nullable` context, as written.
    pub nullable: Option<String>,
    /// The `RootNamespace`; the project file name when the project writes none.
    pub root_namespace: Option<String>,
    /// The `OutputType`, as written.
    pub output_type: Option<String>,
    /// The `Sdk` of the project, as written.
    pub sdk: Option<String>,
    /// The namespaces of `<Using Include=...>` items.
    pub usings: Vec<String>,
    /// The namespaces of `<Using Remove=...>` items.
    pub removed_usings: Vec<String>,
    /// The yes-or-no facts of the project file.
    pub flags: ProjectFlags,
    /// Whether the build writes the assembly attributes (`AssemblyVersion` and the like) itself: the
    /// `GenerateAssemblyInfo` the project writes, else true for an SDK-style project and false for a
    /// classic one; none when it cannot be told.
    pub generate_assembly_info: Option<bool>,
    /// The assembly attributes the project adds with `<AssemblyAttribute Include=...>` items, as written;
    /// `*` when an item is computed and may add any.
    pub assembly_attributes: Vec<String>,
}

const BASE: [&str; 7] = ["System", "System.Collections.Generic", "System.IO", "System.Linq", "System.Net.Http", "System.Threading", "System.Threading.Tasks"];
const HOSTED: [&str; 4] = ["Microsoft.Extensions.Configuration", "Microsoft.Extensions.DependencyInjection", "Microsoft.Extensions.Hosting", "Microsoft.Extensions.Logging"];
const WEB: [&str; 5] = ["System.Net.Http.Json", "Microsoft.AspNetCore.Builder", "Microsoft.AspNetCore.Hosting", "Microsoft.AspNetCore.Http", "Microsoft.AspNetCore.Routing"];

impl ProjectSettings {
    /// The namespaces every file of the project imports without a `using`.
    #[must_use]
    pub fn implicit(&self) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        if self.flags.has(ProjectFlag::ImplicitUsings) {
            let flavor = self.sdk.as_deref().and_then(|sdk| sdk.rsplit('.').next());
            found.extend(BASE.map(str::to_owned));
            if flavor == Some("Web") {
                found.extend(WEB.map(str::to_owned));
            }
            if matches!(flavor, Some("Web" | "Worker")) {
                found.extend(HOSTED.map(str::to_owned));
            }
        }
        found.extend(self.usings.iter().cloned());
        found.retain(|namespace| !self.removed_usings.contains(namespace));
        found.dedup();
        found
    }

    /// The framework the project targets.
    #[must_use]
    pub fn framework(&self) -> Framework {
        Framework::of(&self.target_frameworks)
    }

    /// What the project says about how its files are built.
    #[must_use]
    pub fn properties(&self) -> ProjectProperties {
        ProjectProperties {
            target_frameworks: self.target_frameworks.clone(),
            lang_version: self.lang_version.clone(),
            nullable: self.nullable.clone(),
            root_namespace: self.root_namespace.clone(),
            output_type: self.output_type.clone(),
            directory: self.directory.clone(),
            assembly_gaps: Vec::new(),
            antiforgery_filter: false,
            global_usings: Vec::new(),
        }
    }

    fn covers(&self, path: &str) -> bool {
        self.directory.is_empty() || self.directory == path || path.strip_prefix(&self.directory).is_some_and(|rest| rest.starts_with('/'))
    }
}

/// The project that owns the file `path`: the one in the nearest folder above it.
pub(super) fn owner<'s>(settings: &'s [ProjectSettings], path: &str) -> Option<&'s ProjectSettings> {
    settings.iter().filter(|project| project.covers(path)).max_by_key(|project| project.directory.len())
}

/// One framework for the whole analysis: the lowest and the highest of the projects, or none
/// when a file has no project or a project's target is not read.
pub(super) fn combined(frameworks: &[Option<Framework>]) -> Framework {
    let mut found = Framework::default();
    for (at, framework) in frameworks.iter().enumerate() {
        let Some(Framework { min: Some(min), max: Some(max) }) = framework else { return Framework::default() };
        found = if at == 0 {
            Framework { min: Some(*min), max: Some(*max) }
        } else {
            Framework { min: found.min.map(|m| m.min(*min)), max: found.max.map(|m| m.max(*max)) }
        };
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(directory: &str, sdk: &str, implicit: bool) -> ProjectSettings {
        ProjectSettings { directory: directory.to_owned(), sdk: Some(sdk.to_owned()), flags: ProjectFlags::default().with(ProjectFlag::ImplicitUsings, implicit), target_frameworks: vec!["net8.0".to_owned()], ..ProjectSettings::default() }
    }

    #[test]
    fn the_sdk_decides_the_implicit_usings_and_items_add_and_remove() {
        assert!(project("", "Microsoft.NET.Sdk", false).implicit().is_empty());
        assert_eq!(project("", "Microsoft.NET.Sdk", true).implicit().len(), 7);
        assert!(project("", "Microsoft.NET.Sdk.Web", true).implicit().contains(&"Microsoft.AspNetCore.Http".to_owned()));
        let mut custom = project("", "Microsoft.NET.Sdk.Worker", true);
        custom.usings = vec!["My.Ns".to_owned()];
        custom.removed_usings = vec!["System.Net.Http".to_owned()];
        let found = custom.implicit();
        assert!(found.contains(&"My.Ns".to_owned()) && found.contains(&"Microsoft.Extensions.Hosting".to_owned()) && !found.contains(&"System.Net.Http".to_owned()));
    }

    #[test]
    fn a_file_belongs_to_the_project_in_its_nearest_folder() {
        let all = vec![project("", "A", false), project("src/App", "B", false)];
        assert_eq!(owner(&all, "src/App/Program.cs").and_then(|p| p.sdk.as_deref()), Some("B"));
        assert_eq!(owner(&all, "src/Other/X.cs").and_then(|p| p.sdk.as_deref()), Some("A"));
        assert_eq!(owner(&all, "src/Apple/X.cs").and_then(|p| p.sdk.as_deref()), Some("A"));
        assert_eq!(owner(&[], "a.cs"), None);
    }

    #[test]
    fn the_framework_of_many_files_is_the_lowest_and_unknown_when_one_is_unknown() {
        let known = |min, max| Some(Framework { min: Some(min), max: Some(max) });
        assert_eq!(combined(&[known(8, 8), known(6, 6)]), Framework { min: Some(6), max: Some(8) });
        assert_eq!(combined(&[known(8, 8), None]), Framework::default());
        assert_eq!(combined(&[]), Framework::default());
    }
}
