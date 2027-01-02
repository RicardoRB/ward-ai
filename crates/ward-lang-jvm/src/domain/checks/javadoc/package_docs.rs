//! The Javadoc of a package: the file `package-info.java` and the comment it holds.
use crate::domain::checks::javadoc::comment_tags::is_javadoc;
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;

const FILE: &str = "package-info.java";

/// A `package-info.java` whose package declaration has no Javadoc comment before it; a block
/// comment that is not Javadoc does not count.
pub fn missing_javadoc_package() -> FindBoxed {
    Box::new(|root, unit| {
        if !(unit.path() == FILE || unit.path().ends_with(&format!("/{FILE}"))) {
            return Vec::new();
        }
        let Some(declaration) = kid(root, "packageDeclaration") else { return Vec::new() };
        let before = root.children.iter().take_while(|c| !std::ptr::eq(*c, declaration)).last();
        if before.is_some_and(is_javadoc) { Vec::new() } else { vec![Hit::at(declaration.span)] }
    })
}

/// A folder with Java source files and no `package-info.java`; one finding for the folder, on its
/// first file.
pub struct PackageInfoCheck {
    /// The text of the finding.
    pub message: String,
}

impl PackageInfoCheck {
    fn files_by_folder(trees: &BTreeMap<String, SyntaxNode>) -> BTreeMap<&str, Vec<(&str, &SyntaxNode)>> {
        let mut folders: BTreeMap<&str, Vec<(&str, &SyntaxNode)>> = BTreeMap::new();
        for (path, tree) in trees {
            let (folder, name) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
            if name != "module-info.java" {
                folders.entry(folder).or_default().push((name, tree));
            }
        }
        folders
    }
}

impl ProjectCheck for PackageInfoCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        Self::files_by_folder(trees)
            .into_iter()
            .filter(|(_, files)| !files.iter().any(|(name, _)| *name == FILE))
            .filter_map(|(folder, files)| {
                let (name, tree) = files.first()?;
                let path = if folder.is_empty() { (*name).to_owned() } else { format!("{folder}/{name}") };
                Some(ProjectMatch { path, span: Some(tree.span), message: self.message.clone() })
            })
            .collect()
    }
}
