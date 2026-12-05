//! Writes `THIRD-PARTY-LICENSES`: the packages grouped by license, then the full text of every
//! license used.

use super::{Document, LicenseService, PackageLicense};
use crate::domain::dependency::InventoryError;
use crate::domain::license::LicenseTexts;
use crate::domain::project::Project;
use std::collections::{BTreeMap, BTreeSet};

const UNKNOWN: &str = "Unknown license";
const RULE: &str = "================================================================";

pub struct NoticeService {
    licenses: LicenseService,
    texts: Box<dyn LicenseTexts>,
}

impl NoticeService {
    pub fn new(licenses: LicenseService, texts: Box<dyn LicenseTexts>) -> NoticeService {
        NoticeService { licenses, texts }
    }

    pub fn generate(&self, project: &Project, scopes: &[String]) -> Result<Document, InventoryError> {
        let all = self.licenses.licenses(project, scopes)?;
        let mut by_license: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for entry in &all {
            let key = entry.expression.as_ref().map_or_else(|| UNKNOWN.to_owned(), |expression| expression.render());
            by_license.entry(key).or_default().push(label(entry));
        }
        let used: BTreeSet<String> =
            all.iter().filter_map(|entry| entry.expression.as_ref()).flat_map(|expression| expression.identifiers()).collect();
        let warnings = all
            .iter()
            .filter(|entry| !entry.known())
            .map(|entry| format!("ward licenses: {} has an unknown license: {}", entry.dependency.purl(), entry.unknown_reason()))
            .collect();
        Ok(Document { content: self.render(all.len(), &by_license, &used), warnings })
    }

    fn render(&self, count: usize, by_license: &BTreeMap<String, Vec<String>>, used: &BTreeSet<String>) -> String {
        if count == 0 {
            return "The project has no dependencies.\n".to_owned();
        }
        let mut out = format!("Lists of {count} third-party dependencies.\n");
        for (license, packages) in by_license {
            out.push_str(&format!("\n{license}\n"));
            let mut sorted = packages.clone();
            sorted.sort();
            for package in &sorted {
                out.push_str(&format!("    {package}\n"));
            }
        }
        for id in used {
            out.push_str(&format!("\n{RULE}\n{id}\n{RULE}\n\n"));
            let text = self.texts.text(id).map_or_else(|| format!("The text of {id} is not bundled with Ward."), |text| strip(&text));
            out.push_str(&text);
            out.push('\n');
        }
        out
    }
}

/// Java's `String.strip`: removes Unicode white space at both ends.
fn strip(text: &str) -> String {
    text.trim().to_owned()
}

fn label(entry: &PackageLicense) -> String {
    let id = &entry.dependency.id;
    format!("{}:{} [{}]", id.name, id.version, id.ecosystem.purl_type())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dependency::{DependencyScope, Ecosystem, InventoryError};
    use crate::domain::license::LicenseTexts;
    use crate::domain::test_support::{dependency, licenses, project, FakeCatalog, FakeLicenses, FakeSource};
    use std::collections::HashMap;

    struct Texts;

    impl LicenseTexts for Texts {
        fn text(&self, id: &str) -> Option<String> {
            (id == "MIT").then(|| "\n MIT text \n".to_owned())
        }

        fn ids(&self) -> BTreeSet<String> {
            BTreeSet::from(["MIT".to_owned()])
        }
    }

    fn notice(source: FakeSource, readers: FakeLicenses) -> NoticeService {
        NoticeService::new(LicenseService::new(Box::new(source), licenses(readers), Box::new(FakeCatalog)), Box::new(Texts))
    }

    #[test]
    fn groups_packages_by_license_sorted_and_appends_the_texts_it_has() {
        let all = ["g:b", "g:a", "g:c", "g:x"]
            .iter()
            .map(|name| dependency(Ecosystem::Maven, name, "1", DependencyScope::Runtime, true))
            .collect();
        let readers = FakeLicenses::with(&[("g:a", "MIT"), ("g:b", "MIT"), ("g:c", "Apache-2.0")]);
        let document = notice(FakeSource::of(all), readers).generate(&project(), &[]).unwrap();
        let expected = format!(
            "Lists of 4 third-party dependencies.\n\nApache-2.0\n    g:c:1 [maven]\n\nMIT\n    g:a:1 [maven]\n    g:b:1 [maven]\n\nUnknown license\n    g:x:1 [maven]\n\n{RULE}\nApache-2.0\n{RULE}\n\nThe text of Apache-2.0 is not bundled with Ward.\n\n{RULE}\nMIT\n{RULE}\n\nMIT text\n"
        );
        assert_eq!(document.content, expected);
        assert_eq!(document.warnings, vec!["ward licenses: pkg:maven/g/x@1 has an unknown license: nothing installed"]);
    }

    #[test]
    fn says_so_when_there_are_no_dependencies_and_fails_when_the_inventory_does() {
        let none = notice(FakeSource::of(vec![]), FakeLicenses(HashMap::new())).generate(&project(), &[]).unwrap();
        assert_eq!(none.content, "The project has no dependencies.\n");
        let failing = notice(FakeSource(Err(InventoryError::new("/p", "mvn", "boom", "fix"))), FakeLicenses(HashMap::new()));
        assert!(failing.generate(&project(), &[]).is_err());
    }
}
