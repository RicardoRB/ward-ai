//! Wires the license services explicitly, as the Dagger modules of 0.12.x do.

use crate::application::license::{LicenseService, NoticeService, SbomService};
use crate::domain::dependency::Ecosystem;
use crate::domain::license::LicenseMetadata;
use crate::domain::process::CommandRunner;
use crate::infrastructure::dependency::ToolchainDependencies;
use crate::infrastructure::license::{BuildFileProjectName, BundledLicenseCatalog, BundledLicenseTexts, CargoLicenseMetadata, NodeLicenseMetadata, NugetLicenseMetadata, PomLicenseMetadata, PythonLicenseMetadata, SwiftLicenseMetadata};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The Gradle module cache under `GRADLE_USER_HOME`, else under `home/.gradle`.
fn gradle_cache(home: &Path, gradle_home: Option<&str>) -> PathBuf {
    let base = gradle_home.map_or_else(|| home.join(".gradle"), PathBuf::from);
    base.join("caches/modules-2/files-2.1")
}

/// `CARGO_HOME`, else `~/.cargo`.
fn cargo_home(home: &Path, configured: Option<String>) -> PathBuf {
    configured.filter(|folder| !folder.is_empty()).map_or_else(|| home.join(".cargo"), PathBuf::from)
}

/// `NUGET_PACKAGES`, else `~/.nuget/packages`.
fn nuget_packages(home: &Path, configured: Option<String>) -> PathBuf {
    configured.filter(|folder| !folder.is_empty()).map_or_else(|| home.join(".nuget/packages"), PathBuf::from)
}

pub fn license_service(runner: Rc<dyn CommandRunner>, home: &Path, gradle_home: Option<&str>, offline: bool) -> LicenseService {
    let mut readers: HashMap<Ecosystem, Box<dyn LicenseMetadata>> = HashMap::new();
    readers.insert(Ecosystem::Maven, Box::new(PomLicenseMetadata::new(home.join(".m2/repository"), gradle_cache(home, gradle_home))));
    readers.insert(Ecosystem::PyPi, Box::new(PythonLicenseMetadata::new(Box::new(BundledLicenseCatalog::new()), std::env::var("VIRTUAL_ENV").ok())));
    readers.insert(Ecosystem::Npm, Box::new(NodeLicenseMetadata));
    readers.insert(Ecosystem::CratesIo, Box::new(CargoLicenseMetadata::new(cargo_home(home, std::env::var("CARGO_HOME").ok()))));
    readers.insert(Ecosystem::NuGet, Box::new(NugetLicenseMetadata::new(nuget_packages(home, std::env::var("NUGET_PACKAGES").ok()))));
    readers.insert(Ecosystem::SwiftUrl, Box::new(SwiftLicenseMetadata::new(Box::new(BundledLicenseTexts))));
    LicenseService::new(Box::new(ToolchainDependencies::new(runner, offline)), readers, Box::new(BundledLicenseCatalog::new()))
}

pub fn sbom_service(runner: Rc<dyn CommandRunner>, home: &Path, gradle_home: Option<&str>, offline: bool, version: &str) -> SbomService {
    SbomService::new(license_service(runner, home, gradle_home, offline), Box::new(BuildFileProjectName), version)
}

pub fn notice_service(runner: Rc<dyn CommandRunner>, home: &Path, gradle_home: Option<&str>, offline: bool) -> NoticeService {
    NoticeService::new(license_service(runner, home, gradle_home, offline), Box::new(BundledLicenseTexts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_and_nuget_folders_follow_their_variables() {
        let home = Path::new("/h");
        assert_eq!((cargo_home(home, None), cargo_home(home, Some("/c".to_owned())), cargo_home(home, Some(String::new()))), (PathBuf::from("/h/.cargo"), PathBuf::from("/c"), PathBuf::from("/h/.cargo")));
        assert_eq!((nuget_packages(home, None), nuget_packages(home, Some("/n".to_owned()))), (PathBuf::from("/h/.nuget/packages"), PathBuf::from("/n")));
    }

    #[test]
    fn the_gradle_cache_follows_gradle_user_home() {
        assert_eq!(gradle_cache(Path::new("/h"), None), PathBuf::from("/h/.gradle/caches/modules-2/files-2.1"));
        assert_eq!(gradle_cache(Path::new("/h"), Some("/g")), PathBuf::from("/g/caches/modules-2/files-2.1"));
    }
}
