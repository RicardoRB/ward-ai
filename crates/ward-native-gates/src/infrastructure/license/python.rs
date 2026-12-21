//! A Python package's license from the metadata its installer left in the project's virtual
//! environment (`.venv` or `venv` in the member directory or the project root, or the directory
//! named by `VIRTUAL_ENV`): `METADATA` of a `.dist-info` or `PKG-INFO` of an `.egg-info`. The order
//! of preference is `License-Expression`, a short recognizable `License`, then `License ::`
//! classifiers. Ward never runs pip or uv, and uses a file only when its `Version` equals the
//! inventory's.

use crate::domain::dependency::Dependency;
use crate::domain::license::{DeclaredEntry, DeclaredLicense, LicenseCatalog, LicenseLookup, LicenseMetadata, LicenseNormalizer, Reason};
use crate::domain::project::Project;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_LICENSE_FIELD: usize = 100;
const CLASSIFIER_PREFIX: &str = "License :: ";
const OSI_PREFIX: &str = "OSI Approved :: ";
const ENVIRONMENTS: [&str; 2] = [".venv", "venv"];

pub struct PythonLicenseMetadata {
    catalog: Box<dyn LicenseCatalog>,
    virtual_env: Option<String>,
}

impl PythonLicenseMetadata {
    /// `virtual_env` is the value of `VIRTUAL_ENV`, when it is set.
    pub fn new(catalog: Box<dyn LicenseCatalog>, virtual_env: Option<String>) -> PythonLicenseMetadata {
        PythonLicenseMetadata { catalog, virtual_env }
    }

    fn declared(&self, fields: &Fields) -> LicenseLookup {
        let expression = fields.first("License-Expression");
        if !expression.is_empty() {
            return LicenseLookup::found(DeclaredLicense::of(expression), "metadata");
        }
        let license = fields.first("License");
        let short = !license.is_empty() && license.chars().count() <= MAX_LICENSE_FIELD && !license.contains('\n');
        if short && LicenseNormalizer::new(self.catalog.as_ref()).normalize(&DeclaredLicense::of(license)).is_some() {
            return LicenseLookup::found(DeclaredLicense::of(license), "metadata");
        }
        let classified: Vec<DeclaredEntry> = fields.all("Classifier").into_iter().filter_map(|classifier| self.classifier(classifier)).map(|id| DeclaredEntry::new(&id, "")).collect();
        if classified.is_empty() {
            return LicenseLookup::missing(Reason::NoLicenseDeclared, "the metadata names no license Ward recognizes");
        }
        LicenseLookup::found(DeclaredLicense::new(classified), "metadata")
    }

    fn classifier(&self, classifier: &str) -> Option<String> {
        let name = classifier.strip_prefix(CLASSIFIER_PREFIX)?;
        self.catalog.classifier(name.strip_prefix(OSI_PREFIX).unwrap_or(name)).or_else(|| self.catalog.classifier(name))
    }

    fn site_packages(&self, project: &Project, module_path: &str) -> Vec<PathBuf> {
        let member = project.root.join(module_path);
        let mut environments: Vec<PathBuf> = Vec::new();
        for name in ENVIRONMENTS {
            environments.push(member.join(name));
            environments.push(project.root.join(name));
        }
        environments.extend(self.virtual_env.iter().filter(|value| !value.trim().is_empty()).map(PathBuf::from));
        let mut unique: Vec<PathBuf> = Vec::new();
        for environment in environments {
            if !unique.contains(&environment) {
                unique.push(environment);
            }
        }
        unique.iter().flat_map(|environment| sites_of(environment)).collect()
    }
}

impl LicenseMetadata for PythonLicenseMetadata {
    fn lookup(&self, project: &Project, module_path: &str, dependency: &Dependency) -> LicenseLookup {
        let wanted = normalize(&dependency.id.name);
        let version = &dependency.id.version;
        let mut found = false;
        for site in self.site_packages(project, module_path) {
            for info in metadata_files(&site, &wanted) {
                let fields = Fields::read(&info);
                if fields.first("Version") == version {
                    return self.declared(&fields);
                }
                found = true;
            }
        }
        if found {
            return LicenseLookup::missing(Reason::VersionMismatch, &format!("the installed version differs from {version}"));
        }
        LicenseLookup::missing(Reason::NotInstalled, &format!("{} is not installed in a virtual environment", dependency.id.name))
    }
}

fn sites_of(environment: &Path) -> Vec<PathBuf> {
    let mut sites = Vec::new();
    let windows = environment.join("Lib").join("site-packages");
    if windows.is_dir() {
        sites.push(windows);
    }
    let mut libs: Vec<PathBuf> = fs::read_dir(environment.join("lib"))
        .map(|listed| listed.flatten().map(|entry| entry.path()).filter(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("python"))).map(|path| path.join("site-packages")).filter(|path| path.is_dir()).collect())
        .unwrap_or_default();
    libs.sort();
    sites.extend(libs);
    sites
}

fn metadata_files(site: &Path, wanted: &str) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = fs::read_dir(site).map(|listed| listed.flatten().map(|entry| entry.path()).collect()).unwrap_or_default();
    entries.sort();
    entries.iter().filter_map(|entry| metadata_file(entry, wanted)).collect()
}

fn metadata_file(entry: &Path, wanted: &str) -> Option<PathBuf> {
    let name = entry.file_name()?.to_string_lossy().into_owned();
    let (stem, file) = name.strip_suffix(".dist-info").map(|stem| (stem, "METADATA")).or_else(|| name.strip_suffix(".egg-info").map(|stem| (stem, "PKG-INFO")))?;
    let package = &stem[..stem.find('-').filter(|dash| *dash > 0)?];
    let path = entry.join(file);
    (normalize(package) == wanted && path.is_file()).then_some(path)
}

/// A project name as PEP 503 normalizes it.
fn normalize(name: &str) -> String {
    let mut out = String::new();
    for character in name.to_lowercase().chars() {
        let separator = matches!(character, '-' | '_' | '.');
        if !(separator && out.ends_with('-')) {
            out.push(if separator { '-' } else { character });
        }
    }
    out
}

/// The header fields of a metadata file: the lines before the first blank line.
struct Fields(Vec<(String, String)>);

impl Fields {
    fn read(file: &Path) -> Fields {
        let Ok(text) = fs::read_to_string(file) else { return Fields(Vec::new()) };
        let pairs = text
            .lines()
            .take_while(|line| !line.trim().is_empty())
            .filter(|line| !line.starts_with(char::is_whitespace))
            .filter_map(|line| line.split_once(':').filter(|(key, _)| !key.is_empty()))
            .map(|(key, value)| (key.to_owned(), value.trim().to_owned()))
            .collect();
        Fields(pairs)
    }

    fn first(&self, key: &str) -> &str {
        self.all(key).first().copied().unwrap_or("")
    }

    fn all(&self, key: &str) -> Vec<&str> {
        self.0.iter().filter(|(name, _)| name.eq_ignore_ascii_case(key)).map(|(_, value)| value.as_str()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dependency::{DependencyScope, Ecosystem};
    use crate::domain::project::BuildTool;
    use crate::domain::test_support::dependency;
    use crate::infrastructure::license::BundledLicenseCatalog;

    fn info(root: &Path, dir: &str, metadata: &str) {
        let folder = root.join(".venv/lib/python3.12/site-packages").join(dir);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(if dir.ends_with(".egg-info") { "PKG-INFO" } else { "METADATA" }), metadata).unwrap();
    }

    #[test]
    fn prefers_the_expression_then_a_short_license_then_classifiers_and_names_what_is_missing() {
        let root = std::env::temp_dir().join(format!("ward-python-license-{}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root).expect("clean");
        }
        info(&root, "Alpha_Pkg-1.0.dist-info", "Name: alpha\nVersion: 1.0\nLicense-Expression: MIT\nLicense: other\n\nLicense: ignored body\n");
        info(&root, "beta-2.0.dist-info", "Name: beta\nVersion: 2.0\nLicense: MIT\n");
        info(&root, "gamma-3.0.egg-info", "Name: gamma\nVersion: 3.0\nLicense: See the file\nClassifier: License :: OSI Approved :: MIT License\n");
        info(&root, "delta-4.0.dist-info", "Name: delta\nVersion: 4.0\n");
        let reader = PythonLicenseMetadata::new(Box::new(BundledLicenseCatalog::new()), None);
        let project = Project::new(root.clone(), BuildTool::Uv, false);
        let look = |name: &str, version: &str| reader.lookup(&project, "", &dependency(Ecosystem::PyPi, name, version, DependencyScope::Runtime, true));
        assert_eq!(look("alpha-pkg", "1.0").license.unwrap().describe(), "MIT");
        assert_eq!(look("beta", "2.0").license.unwrap().describe(), "MIT");
        assert_eq!(look("gamma", "3.0").license.unwrap().describe(), "MIT");
        assert_eq!(look("delta", "4.0").reason, Some(Reason::NoLicenseDeclared));
        assert_eq!(look("beta", "9").reason, Some(Reason::VersionMismatch));
        assert_eq!(look("zeta", "1").reason, Some(Reason::NotInstalled));
        fs::remove_dir_all(&root).expect("cleanup");
    }

    #[test]
    fn names_are_normalized_as_pep_503_does() {
        assert_eq!(normalize("Zope.Interface__x"), "zope-interface-x");
    }
}
