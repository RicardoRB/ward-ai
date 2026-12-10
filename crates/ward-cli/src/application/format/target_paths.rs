//! Narrows the selected files to the paths the user named, relative to the project root.

use crate::domain::config::WardError;
use crate::domain::format::FormatTarget;
use crate::domain::paths;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The selected files that the paths cover, sorted by path. A path that covers no selected file is
/// an error, and so is a path outside the project.
pub(super) fn select(root: &Path, all: &[FormatTarget], named: &[PathBuf]) -> Result<Vec<FormatTarget>, WardError> {
    let root = paths::normalize(root);
    let mut chosen: BTreeMap<&str, &FormatTarget> = BTreeMap::new();
    for path in named {
        let wanted = relative(&root, path)?;
        let before = chosen.len();
        let covered = all.iter().filter(|target| covers(&wanted, &target.relative_path));
        chosen.extend(covered.map(|target| (target.relative_path.as_str(), target)));
        if chosen.len() == before && !all.iter().any(|target| covers(&wanted, &target.relative_path)) {
            return Err(WardError::new(format!("No formattable file at {wanted}.")));
        }
    }
    Ok(chosen.into_values().cloned().collect())
}

/// Resolves a path against the project root, as if the command ran there.
fn relative(root: &Path, path: &Path) -> Result<String, WardError> {
    let absolute = paths::normalize(&root.join(path));
    match absolute.strip_prefix(root) {
        Ok(inside) => Ok(inside.to_string_lossy().replace('\\', "/")),
        Err(_) => Err(WardError::new(format!("{} is outside the project.", path.display()))),
    }
}

fn covers(wanted: &str, file: &str) -> bool {
    wanted.is_empty() || file == wanted || file.starts_with(&format!("{wanted}/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::format::{ByteOrderMark, FormatLayout, FormatSettings};
    use ward_analysis_api::domain::format::FormatOptions;
    use ward_analysis_api::domain::ir::AnalysisLanguage;

    fn target(path: &str) -> FormatTarget {
        FormatTarget {
            relative_path: path.to_owned(),
            language: AnalysisLanguage::Python,
            settings: FormatSettings {
                enabled: true,
                layout: FormatLayout { line_ending: None, insert_final_newline: true, byte_order_mark: ByteOrderMark::Preserve },
                options: FormatOptions::default(),
            },
        }
    }

    fn names(found: &[FormatTarget]) -> Vec<&str> {
        found.iter().map(|t| t.relative_path.as_str()).collect()
    }

    fn pick(named: &[&str]) -> Result<Vec<FormatTarget>, WardError> {
        let all = [target("a.py"), target("src/b.py"), target("src/c.py"), target("srcx/d.py")];
        select(Path::new("/p"), &all, &named.iter().map(PathBuf::from).collect::<Vec<_>>())
    }

    #[test]
    fn a_file_or_a_folder_covers_the_files_under_it_sorted_and_once() {
        assert_eq!(names(&pick(&["src", "src/b.py", "a.py"]).unwrap()), ["a.py", "src/b.py", "src/c.py"]);
        assert_eq!(names(&pick(&["/p/srcx"]).unwrap()), ["srcx/d.py"]);
        assert_eq!(names(&pick(&["."]).unwrap()).len(), 4);
    }

    #[test]
    fn a_path_that_covers_nothing_or_leaves_the_project_is_an_error() {
        assert_eq!(pick(&["nothere.py"]).unwrap_err().0, "No formattable file at nothere.py.");
        assert_eq!(pick(&["../x.py"]).unwrap_err().0, "../x.py is outside the project.");
        assert_eq!(pick(&["/q/x.py"]).unwrap_err().0, "/q/x.py is outside the project.");
    }
}
