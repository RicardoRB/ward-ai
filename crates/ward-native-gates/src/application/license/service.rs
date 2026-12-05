//! The license lookup that the `license` gate, `ward sbom` and `ward licenses` share: takes the
//! packages of the dependency inventory, finds each one's declared license in local metadata and
//! normalizes it to an SPDX expression. Never touches the network.

use crate::domain::dependency::{Dependency, DependencySource, Ecosystem, InventoryError, PackageId};
use crate::domain::license::{
    LicenseCatalog, LicenseExpression, LicenseLookup, LicenseMetadata, LicenseNormalizer, Reason,
};
use crate::domain::project::Project;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageLicense {
    pub dependency: Dependency,
    pub lookup: LicenseLookup,
    pub expression: Option<LicenseExpression>,
}

impl PackageLicense {
    pub fn known(&self) -> bool {
        self.expression.is_some()
    }

    pub fn declared(&self) -> String {
        self.lookup.license.as_ref().map(|license| license.describe()).unwrap_or_default()
    }

    pub fn unknown_reason(&self) -> String {
        if !self.lookup.present() {
            return self.lookup.detail.clone();
        }
        format!("the declared license \"{}\" is not an SPDX license Ward recognizes", self.declared())
    }
}

pub struct LicenseService {
    inventory: Box<dyn DependencySource>,
    readers: HashMap<Ecosystem, Box<dyn LicenseMetadata>>,
    catalog: Box<dyn LicenseCatalog>,
}

impl LicenseService {
    pub fn new(
        inventory: Box<dyn DependencySource>,
        readers: HashMap<Ecosystem, Box<dyn LicenseMetadata>>,
        catalog: Box<dyn LicenseCatalog>,
    ) -> LicenseService {
        LicenseService { inventory, readers, catalog }
    }

    /// The license of every distinct package of `project` whose scope is in `scopes` (lower-case
    /// names; empty means every scope), ordered by package.
    pub fn licenses(&self, project: &Project, scopes: &[String]) -> Result<Vec<PackageLicense>, InventoryError> {
        let resolved = self.inventory.read(project)?;
        let mut seen: HashSet<PackageId> = HashSet::new();
        let mut result = Vec::new();
        for module in &resolved.modules {
            for dependency in &module.dependencies {
                if included(dependency, scopes) && seen.insert(dependency.id.clone()) {
                    result.push(self.resolve(project, &module.module_path, dependency));
                }
            }
        }
        result.sort_by(|a, b| a.dependency.id.cmp(&b.dependency.id));
        Ok(result)
    }

    fn resolve(&self, project: &Project, module_path: &str, dependency: &Dependency) -> PackageLicense {
        let lookup = self.readers.get(&dependency.id.ecosystem).map_or_else(
            || LicenseLookup::missing(Reason::NotInstalled, "no license reader"),
            |reader| reader.lookup(project, module_path, dependency),
        );
        let expression = lookup.license.as_ref().and_then(|license| LicenseNormalizer::new(self.catalog.as_ref()).normalize(license));
        let ecosystem = dependency.id.ecosystem.purl_type();
        match &expression {
            Some(_) => log::debug!("event=license-resolved ecosystem={ecosystem} source={}", lookup.detail),
            None => {
                let reason = if lookup.present() { "unrecognized" } else { lookup.reason.map_or("", Reason::name) };
                log::debug!("event=license-unknown ecosystem={ecosystem} reason={reason}");
            }
        }
        PackageLicense { dependency: dependency.clone(), lookup, expression }
    }
}

fn included(dependency: &Dependency, scopes: &[String]) -> bool {
    scopes.is_empty() || scopes.iter().any(|scope| scope == dependency.scope.name())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dependency::DependencyScope;
    use crate::domain::test_support::{dependency, licenses, project, FakeCatalog, FakeLicenses, FakeSource};

    fn service(source: FakeSource, readers: HashMap<Ecosystem, Box<dyn LicenseMetadata>>) -> LicenseService {
        LicenseService::new(Box::new(source), readers, Box::new(FakeCatalog))
    }

    #[test]
    fn lists_each_distinct_package_once_sorted_and_filtered_by_scope() {
        let all = vec![
            dependency(Ecosystem::Maven, "g:b", "1", DependencyScope::Runtime, true),
            dependency(Ecosystem::Maven, "g:a", "1", DependencyScope::Runtime, false),
            dependency(Ecosystem::Maven, "g:t", "1", DependencyScope::Test, true),
        ];
        let service = service(FakeSource::of(all), licenses(FakeLicenses::with(&[("g:a", "MIT"), ("g:b", "Apache-2.0")])));
        let runtime = service.licenses(&project(), &["runtime".to_owned()]).unwrap();
        assert_eq!(runtime.iter().map(|l| l.dependency.id.name.as_str()).collect::<Vec<_>>(), vec!["g:a", "g:b"]);
        assert_eq!(service.licenses(&project(), &[]).unwrap().len(), 3);
    }

    #[test]
    fn unknown_licenses_say_why() {
        let all = vec![
            dependency(Ecosystem::Maven, "g:lost", "1", DependencyScope::Runtime, true),
            dependency(Ecosystem::Maven, "g:odd", "1", DependencyScope::Runtime, true),
            dependency(Ecosystem::Npm, "left-pad", "1.0.0", DependencyScope::Runtime, true),
        ];
        let service = service(FakeSource::of(all), licenses(FakeLicenses::with(&[("g:odd", "Strange License")])));
        let found = service.licenses(&project(), &[]).unwrap();
        let by = |name: &str| found.iter().find(|l| l.dependency.id.name == name).unwrap();
        assert_eq!(by("g:lost").unknown_reason(), "nothing installed");
        assert_eq!(by("g:odd").unknown_reason(), "the declared license \"Strange License\" is not an SPDX license Ward recognizes");
        assert_eq!(by("left-pad").unknown_reason(), "no license reader");
        assert!(!by("g:odd").known() && by("g:odd").declared() == "Strange License" && by("g:lost").declared().is_empty());
    }

    #[test]
    fn an_inventory_that_fails_is_an_error_never_an_empty_list() {
        let failing = FakeSource(Err(InventoryError::new("/p", "mvn", "boom", "fix it")));
        let error = service(failing, HashMap::new()).licenses(&project(), &[]).unwrap_err();
        assert_eq!(error.to_string(), "Cannot read the dependencies of /p: mvn: boom. Fix: fix it");
    }
}
