//! An in-memory repository (tag `v1.0.0`) and working tree for the `api-compat` gate tests of the
//! language crates: both hold the same files, keyed by path, and `Repository` serves its files as
//! the revision `v1.0.0`.

use std::collections::BTreeMap;
use std::path::Path;
use ward_native_gates::domain::api_compat::{RevisionFiles, RevisionReadError, RevisionSnapshot, WorkingFiles};

#[derive(Clone, Default)]
pub struct Files(BTreeMap<String, String>);

impl Files {
    fn listed(&self, directory: &str) -> Vec<String> {
        let prefix = if directory.is_empty() { String::new() } else { format!("{directory}/") };
        self.0.keys().filter_map(|n| n.strip_prefix(&prefix)).map(str::to_owned).collect()
    }
}

impl RevisionSnapshot for Files {
    fn read(&self, path: &str) -> Result<Option<String>, RevisionReadError> {
        Ok(self.0.get(path).cloned())
    }

    fn files(&self, directory: &str) -> Vec<String> {
        self.listed(directory)
    }
}

pub struct Repository(pub Files);

impl RevisionFiles for Repository {
    fn resolve(&self, _: &Path, revision: &str) -> Option<String> {
        (revision == "HEAD" || revision == "refs/tags/v1.0.0").then(|| revision.to_owned())
    }

    fn tags_reachable_from(&self, _: &Path, _: &str) -> Vec<String> {
        vec!["v1.0.0".to_owned()]
    }

    fn tags_at(&self, _: &Path, _: &str) -> Vec<String> {
        Vec::new()
    }

    fn is_shallow(&self, _: &Path) -> bool {
        false
    }

    fn open(&self, _: &Path, _: &str) -> Box<dyn RevisionSnapshot> {
        Box::new(self.0.clone())
    }
}

impl WorkingFiles for Files {
    fn files(&self, _: &Path, directory: &str) -> Vec<String> {
        self.listed(directory)
    }

    fn read(&self, _: &Path, path: &str) -> Option<String> {
        self.0.get(path).cloned()
    }
}

pub fn files(entries: &[(&str, &str)]) -> Files {
    Files(entries.iter().map(|(p, t)| ((*p).to_owned(), (*t).to_owned())).collect())
}
