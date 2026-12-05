//! Wires the license services explicitly, as the Dagger modules of 0.12.x do.

use crate::application::license::{LicenseService, NoticeService, SbomService};
use crate::domain::dependency::Ecosystem;
use crate::domain::license::LicenseMetadata;
use crate::domain::process::CommandRunner;
use crate::infrastructure::dependency::maven::MavenDependencySource;
use crate::infrastructure::license::{BundledLicenseCatalog, BundledLicenseTexts, JvmProjectName, PomLicenseMetadata};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The Gradle module cache under `GRADLE_USER_HOME`, else under `home/.gradle`.
fn gradle_cache(home: &Path, gradle_home: Option<&str>) -> PathBuf {
    let base = gradle_home.map_or_else(|| home.join(".gradle"), PathBuf::from);
    base.join("caches/modules-2/files-2.1")
}

pub fn license_service(runner: Rc<dyn CommandRunner>, home: &Path, gradle_home: Option<&str>, offline: bool) -> LicenseService {
    let mut readers: HashMap<Ecosystem, Box<dyn LicenseMetadata>> = HashMap::new();
    readers.insert(Ecosystem::Maven, Box::new(PomLicenseMetadata::new(home.join(".m2/repository"), gradle_cache(home, gradle_home))));
    LicenseService::new(Box::new(MavenDependencySource::new(runner, offline)), readers, Box::new(BundledLicenseCatalog::new()))
}

pub fn sbom_service(runner: Rc<dyn CommandRunner>, home: &Path, gradle_home: Option<&str>, offline: bool, version: &str) -> SbomService {
    SbomService::new(license_service(runner, home, gradle_home, offline), Box::new(JvmProjectName), version)
}

pub fn notice_service(runner: Rc<dyn CommandRunner>, home: &Path, gradle_home: Option<&str>, offline: bool) -> NoticeService {
    NoticeService::new(license_service(runner, home, gradle_home, offline), Box::new(BundledLicenseTexts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gradle_cache_follows_gradle_user_home() {
        assert_eq!(gradle_cache(Path::new("/h"), None), PathBuf::from("/h/.gradle/caches/modules-2/files-2.1"));
        assert_eq!(gradle_cache(Path::new("/h"), Some("/g")), PathBuf::from("/g/caches/modules-2/files-2.1"));
    }
}
