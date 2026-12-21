//! The `<license>` element of a package's `.nuspec` in the NuGet global-packages folder
//! (`<folder>/<id>/<version>/<id>.nuspec`, lower case). An SPDX expression is the declared license.
//! A license file is not read and a `licenseUrl` is never guessed from, so both leave the package
//! without a recognized license.

use crate::domain::dependency::Dependency;
use crate::domain::license::{DeclaredLicense, LicenseLookup, LicenseMetadata, Reason};
use crate::domain::project::Project;
use ward_analysis_engine::domain::regex::StdBuiltin;
use std::fs;
use std::path::PathBuf;

const EXPRESSION: &str = "expression";

pub struct NugetLicenseMetadata {
    packages: PathBuf,
}

impl NugetLicenseMetadata {
    /// `packages` is the global-packages folder.
    pub fn new(packages: PathBuf) -> NugetLicenseMetadata {
        NugetLicenseMetadata { packages }
    }
}

impl LicenseMetadata for NugetLicenseMetadata {
    fn lookup(&self, _: &Project, _: &str, dependency: &Dependency) -> LicenseLookup {
        let id = dependency.id.name.to_lowercase();
        let nuspec = self.packages.join(&id).join(dependency.id.version.to_lowercase()).join(format!("{id}.nuspec"));
        if !nuspec.is_file() {
            return LicenseLookup::missing(Reason::NotInstalled, &format!("{} is not in the NuGet packages folder", dependency.id.name));
        }
        match fs::read_to_string(&nuspec) {
            Ok(text) => declared(&text),
            Err(_) => LicenseLookup::missing(Reason::Unrecognized, "the nuspec is unreadable"),
        }
    }
}

fn declared(nuspec: &str) -> LicenseLookup {
    let license = StdBuiltin::new(r"(?s)<license\b([^>]*)>([^<]*)</license>");
    let kind = StdBuiltin::new(r#"type\s*=\s*["']([^"']*)["']"#);
    let Some(found) = license.captures(nuspec) else {
        return LicenseLookup::missing(Reason::NoLicenseDeclared, "the nuspec declares no license element");
    };
    let value = found[2].trim();
    let other_type = kind.captures(&found[1]).is_some_and(|typed| &typed[1] != EXPRESSION);
    if other_type || value.is_empty() {
        return LicenseLookup::missing(Reason::Unrecognized, &format!("the nuspec names a license file, {value}"));
    }
    LicenseLookup::found(DeclaredLicense::of(value), "nuspec")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dependency::{DependencyScope, Ecosystem};
    use crate::domain::project::BuildTool;
    use crate::domain::test_support::dependency;

    #[test]
    fn reads_the_expression_and_rejects_files_and_missing_elements() {
        let root = std::env::temp_dir().join(format!("ward-nuget-license-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).expect("clean");
        }
        for (name, nuspec) in [("a", "<license type=\"expression\">MIT</license>"), ("b", "<license type=\"file\">LICENSE.txt</license>"), ("c", "<id>c</id>")] {
            fs::create_dir_all(root.join(name).join("1.0.0")).unwrap();
            fs::write(root.join(name).join("1.0.0").join(format!("{name}.nuspec")), nuspec).unwrap();
        }
        let reader = NugetLicenseMetadata::new(root.clone());
        let project = Project::new(root.clone(), BuildTool::Dotnet, false);
        let look = |name: &str| reader.lookup(&project, "", &dependency(Ecosystem::NuGet, name, "1.0.0", DependencyScope::Runtime, true));
        assert_eq!(look("A").license.unwrap().describe(), "MIT");
        assert_eq!(look("b").reason, Some(Reason::Unrecognized));
        assert_eq!(look("c").reason, Some(Reason::NoLicenseDeclared));
        assert_eq!(look("d").reason, Some(Reason::NotInstalled));
        fs::remove_dir_all(&root).expect("cleanup");
    }
}
