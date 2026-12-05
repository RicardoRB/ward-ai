//! Writes the CycloneDX 1.6 JSON software bill of materials of a project from its dependency
//! inventory and the license lookup. The document has no serial number and no timestamp and sorts
//! components by package URL, so the same inputs give the same bytes. Transitive packages are
//! components without outgoing edges, because the inventory records no edges between packages.

use super::{Document, Json, LicenseService, PackageLicense};
use crate::domain::dependency::{Ecosystem, InventoryError};
use crate::domain::license::LicenseExpression;
use crate::domain::project::{Project, ProjectNameReader};

const ROOT_REF: &str = "root";

pub struct SbomService {
    licenses: LicenseService,
    names: Box<dyn ProjectNameReader>,
    ward_version: String,
}

impl SbomService {
    pub fn new(licenses: LicenseService, names: Box<dyn ProjectNameReader>, ward_version: &str) -> SbomService {
        SbomService { licenses, names, ward_version: ward_version.to_owned() }
    }

    /// The SBOM of `project`; `name` is the root component name, else the name the build file
    /// declares, else the name of the directory.
    pub fn generate(&self, project: &Project, scopes: &[String], name: Option<&str>) -> Result<Document, InventoryError> {
        let mut all = self.licenses.licenses(project, scopes)?;
        all.sort_by_key(|entry| entry.dependency.purl());
        let mut warnings = Vec::new();
        let mut components = Vec::new();
        let mut dependencies = vec![Json::Number(0)];
        let mut direct = Vec::new();
        for entry in &all {
            let purl = entry.dependency.purl();
            components.push(component(entry));
            dependencies.push(edge(&purl, Vec::new()));
            if entry.dependency.direct() {
                direct.push(purl.clone());
            }
            if !entry.known() {
                warnings.push(format!("ward sbom: {purl} has an unknown license: {}", entry.unknown_reason()));
            }
        }
        dependencies[0] = edge(ROOT_REF, direct);
        let root = self.root_name(project, name);
        let bom = Json::object(vec![
            ("bomFormat", Json::text("CycloneDX")),
            ("specVersion", Json::text("1.6")),
            ("version", Json::Number(1)),
            ("metadata", self.metadata(&root)),
            ("components", Json::Array(components)),
            ("dependencies", Json::Array(dependencies)),
        ]);
        Ok(Document { content: bom.write(), warnings })
    }

    fn root_name(&self, project: &Project, chosen: Option<&str>) -> String {
        chosen
            .map(str::to_owned)
            .or_else(|| self.names.read(project))
            .unwrap_or_else(|| project.root.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default())
    }

    fn metadata(&self, root_name: &str) -> Json {
        let tool = Json::object(vec![
            ("type", Json::text("application")),
            ("name", Json::text("ward")),
            ("version", Json::text(&self.ward_version)),
        ]);
        let root = Json::object(vec![
            ("type", Json::text("application")),
            ("bom-ref", Json::text(ROOT_REF)),
            ("name", Json::text(root_name)),
        ]);
        Json::object(vec![("tools", Json::object(vec![("components", Json::Array(vec![tool]))])), ("component", root)])
    }
}

fn edge(reference: &str, depends_on: Vec<String>) -> Json {
    Json::object(vec![
        ("ref", Json::text(reference)),
        ("dependsOn", Json::Array(depends_on.iter().map(|purl| Json::text(purl)).collect())),
    ])
}

fn component(entry: &PackageLicense) -> Json {
    let dependency = &entry.dependency;
    let name = &dependency.id.name;
    let purl = dependency.purl();
    let mut fields = vec![("type", Json::text("library")), ("bom-ref", Json::text(&purl))];
    let separator = group_separator(dependency.id.ecosystem, name);
    if let Some(at) = separator {
        fields.push(("group", Json::text(&name[..at])));
    }
    fields.push(("name", Json::text(separator.map_or(name.as_str(), |at| &name[at + 1..]))));
    fields.push(("version", Json::text(&dependency.id.version)));
    fields.push(("purl", Json::text(&purl)));
    if let Some(expression) = &entry.expression {
        fields.push(("licenses", Json::Array(vec![license(expression)])));
    }
    Json::object(fields)
}

/// Where the group ends in the package name; `None` when the package has no group.
fn group_separator(ecosystem: Ecosystem, name: &str) -> Option<usize> {
    let at = match ecosystem {
        Ecosystem::Maven => name.find(':'),
        Ecosystem::Npm if name.starts_with('@') => name.find('/'),
        _ => None,
    };
    at.filter(|at| *at > 0)
}

fn license(expression: &LicenseExpression) -> Json {
    match expression {
        LicenseExpression::Term { id, exception: None } => {
            let key = if id.contains("LicenseRef-") { "name" } else { "id" };
            Json::object(vec![("license", Json::object(vec![(key, Json::text(id))]))])
        }
        other => Json::object(vec![("expression", Json::text(&other.render()))]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dependency::DependencyScope;
    use crate::domain::test_support::{dependency, licenses, project, FakeCatalog, FakeLicenses, FakeSource};
    use std::collections::HashMap;

    struct Named(Option<&'static str>);

    impl ProjectNameReader for Named {
        fn read(&self, _: &Project) -> Option<String> {
            self.0.map(str::to_owned)
        }
    }

    fn service(name: Option<&'static str>) -> SbomService {
        let all = vec![
            dependency(Ecosystem::Maven, "org.a:direct", "1.0", DependencyScope::Runtime, true),
            dependency(Ecosystem::Maven, "org.a:deep", "2.0", DependencyScope::Runtime, false),
            dependency(Ecosystem::Maven, "org.a:dual", "3.0", DependencyScope::Runtime, true),
            dependency(Ecosystem::Maven, "org.a:unknown", "4.0", DependencyScope::Runtime, false),
            dependency(Ecosystem::Npm, "@scope/pkg", "1.0.0", DependencyScope::Runtime, false),
            dependency(Ecosystem::Npm, "left-pad", "1.0.0", DependencyScope::Runtime, false),
        ];
        let readers = FakeLicenses::with(&[("org.a:direct", "MIT"), ("org.a:deep", "GPL-2.0+ OR Apache-2.0"), ("org.a:dual", "MIT AND (Apache-2.0 OR GPL-3.0-only)")]);
        let mut all_readers = licenses(readers);
        all_readers.insert(Ecosystem::Npm, Box::new(FakeLicenses::with(&[("@scope/pkg", "LicenseRef-Custom"), ("left-pad", "MIT WITH Classpath-exception-2.0")])));
        let inner = crate::application::license::LicenseService::new(Box::new(FakeSource::of(all)), all_readers, Box::new(FakeCatalog));
        SbomService::new(inner, Box::new(Named(name)), "9.9.9")
    }

    #[test]
    fn describes_components_licenses_edges_and_warnings() {
        let document = service(Some("demo-app")).generate(&project(), &[], None).unwrap();
        let text = &document.content;
        assert!(text.contains("\"name\": \"demo-app\""), "{text}");
        assert!(text.contains("\"version\": \"9.9.9\""));
        assert!(text.contains("\"group\": \"org.a\",\n      \"name\": \"deep\""));
        assert!(text.contains("\"group\": \"@scope\",\n      \"name\": \"pkg\""));
        assert!(text.contains("\"license\": {\n            \"name\": \"LicenseRef-Custom\"\n          }"));
        assert!(text.contains("\"expression\": \"MIT AND (Apache-2.0 OR GPL-3.0-only)\""));
        assert!(text.contains("\"expression\": \"MIT WITH Classpath-exception-2.0\""));
        assert!(text.contains("\"ref\": \"root\",\n      \"dependsOn\": [\n        \"pkg:maven/org.a/direct@1.0\",\n        \"pkg:maven/org.a/dual@3.0\"\n      ]"));
        assert_eq!(document.warnings, vec!["ward sbom: pkg:maven/org.a/unknown@4.0 has an unknown license: nothing installed"]);
    }

    #[test]
    fn the_root_name_is_chosen_then_declared_then_the_directory() {
        let chosen = service(Some("declared")).generate(&project(), &[], Some("chosen")).unwrap().content;
        assert!(chosen.contains("\"name\": \"chosen\""));
        let directory = service(None).generate(&project(), &[], None).unwrap().content;
        assert!(directory.contains("\"bom-ref\": \"root\",\n      \"name\": \"demo\""));
    }

    #[test]
    fn an_empty_inventory_gives_empty_arrays_and_a_failing_inventory_an_error() {
        let empty = SbomService::new(
            crate::application::license::LicenseService::new(Box::new(FakeSource::of(vec![])), HashMap::new(), Box::new(FakeCatalog)),
            Box::new(Named(None)),
            "1",
        );
        let text = empty.generate(&project(), &[], None).unwrap().content;
        assert!(text.contains("\"components\": [],\n  \"dependencies\": [\n    {\n      \"ref\": \"root\",\n      \"dependsOn\": []\n    }\n  ]"));
        let failing = SbomService::new(
            crate::application::license::LicenseService::new(
                Box::new(FakeSource(Err(InventoryError::new("/p", "mvn", "boom", "fix")))),
                HashMap::new(),
                Box::new(FakeCatalog),
            ),
            Box::new(Named(None)),
            "1",
        );
        assert!(failing.generate(&project(), &[], None).is_err());
    }
}
