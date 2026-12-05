//! Which files declare each type, and which of them a file may see: a test source sees the main
//! sources and the tests of its own module, a main source does not see tests.
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::FileSummary;

/// A source folder of the project, the module it belongs to and whether it holds tests.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JvmSourceRoot {
    /// The folder, relative to the project root; empty for the whole project.
    pub directory: String,
    /// The module folder.
    pub module: String,
    /// Whether the folder holds tests.
    pub test: bool,
}

impl JvmSourceRoot {
    fn contains(&self, path: &str) -> bool {
        self.directory.is_empty() || path.starts_with(&format!("{}/", self.directory))
    }
}

pub(super) struct JvmSourceIndex {
    declaring: BTreeMap<String, Vec<String>>,
    roots: Vec<JvmSourceRoot>,
}

impl JvmSourceIndex {
    pub(super) fn new(summaries: &[FileSummary], roots: &[JvmSourceRoot]) -> Self {
        let mut roots = roots.to_vec();
        // The longest folder first, so a nested root wins; the sort is stable, as 0.12.x's was.
        roots.sort_by_key(|root| std::cmp::Reverse(root.directory.chars().count()));
        let mut declaring: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for summary in summaries {
            for symbol in &summary.declared {
                let files = declaring.entry(symbol.name.clone()).or_default();
                if !files.contains(&summary.path) {
                    files.push(summary.path.clone());
                }
            }
        }
        Self { declaring, roots }
    }

    /// The files that declare `type_name` and that `from` may see, in the order they were found.
    pub(super) fn visible_declarations(&self, from: &str, type_name: &str) -> Vec<String> {
        self.declaring.get(type_name).into_iter().flatten().filter(|to| self.visible(from, to)).cloned().collect()
    }

    fn visible(&self, from: &str, to: &str) -> bool {
        let target = self.root_of(to);
        if !target.test {
            return true;
        }
        let source = self.root_of(from);
        source.test && source.module == target.module
    }

    fn root_of(&self, path: &str) -> JvmSourceRoot {
        self.roots.iter().find(|root| root.contains(path)).cloned().unwrap_or_default()
    }
}
