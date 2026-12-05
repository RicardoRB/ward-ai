//! The Git quality hooks init writes: one Ward-owned section per project in the pre-commit and
//! pre-push hooks, where Git runs them or in a tracked folder that every clone shares.

use crate::domain::agent::{IntegrationResult, PlannedFileChange};
use crate::domain::project::Project;
use std::path::{Component, Path, PathBuf};

pub const DEFAULT_FOLDER: &str = ".githooks";

/// Where the hooks go: `None` is the directory Git runs; a shared folder may set `core.hooksPath`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HookPlacement {
    pub shared_folder: Option<String>,
    pub set_hooks_path: bool,
}

impl HookPlacement {
    /// A tracked folder of the repository, normalized; it must stay inside and outside `.git`.
    pub fn shared(folder: &str, set_hooks_path: bool) -> Result<HookPlacement, String> {
        let mut parts: Vec<String> = Vec::new();
        let invalid = || format!("The shared hooks folder must be a repository-relative folder outside .git: {folder}");
        for component in Path::new(folder).components() {
            match component {
                Component::Normal(part) => parts.push(part.to_string_lossy().into_owned()),
                Component::CurDir => {}
                Component::ParentDir if parts.pop().is_some() => {}
                _ => return Err(invalid()),
            }
        }
        if folder.trim().is_empty() || parts.is_empty() || parts[0] == ".git" {
            return Err(invalid());
        }
        Ok(HookPlacement { shared_folder: Some(parts.join("/")), set_hooks_path })
    }

    pub fn teammate_command(&self) -> String {
        format!("git config core.hooksPath {}", self.shared_folder.as_deref().unwrap_or_default())
    }
}

/// A hook file as it was before a run, to restore it.
#[derive(Clone, Debug)]
pub struct HookSnapshot {
    pub path: PathBuf,
    pub content: Option<String>,
    pub executable: bool,
}

/// What an install changed: the result to print and what a rollback restores.
#[derive(Clone, Debug)]
pub struct HookChange {
    pub result: IntegrationResult,
    pub snapshots: Vec<HookSnapshot>,
    /// The root and the previous `core.hooksPath` when the run set it.
    pub hooks_path: Option<(PathBuf, Option<String>)>,
}

/// Port: installs and removes the Ward sections of the quality hooks.
pub trait QualityHooks {
    fn plan(&self, project: &Project, placement: &HookPlacement) -> Vec<PlannedFileChange>;
    fn apply(&self, project: &Project, placement: &HookPlacement) -> Result<HookChange, String>;
    /// Removes this project's sections, or with `dry_run` only lists the files.
    fn remove(&self, project: &Project, dry_run: bool) -> Result<IntegrationResult, String>;
    /// This clone's `core.hooksPath`, when it is set.
    fn hooks_path(&self, project: &Project) -> Option<String>;
    fn rollback(&self, change: &HookChange);
}

/// The section of one project; a nested project's hook runs only when its files changed.
pub struct HookSection {
    project_path: String,
}

const START_MARKER: &str = "# ward-owned: quality-hooks v1 begin";
const END_MARKER: &str = "# ward-owned: quality-hooks v1 end";
const STAGED: &str = "(\n  set --\n  while IFS= read -r ward_path; do\n    if [ -n \"$ward_path\" ]; then set -- \"$@\" \"--path=$ward_path\"; fi\n  done <<WARD_STAGED\n$(git -c core.quotePath=false diff --cached --name-only --diff-filter=ACMR --relative)\nWARD_STAGED\n  ward check --profile pre-commit --format json \"$@\"\n)";
const PUSHED: &str = "(\n  set --\n  while IFS= read -r ward_path; do\n    if [ -n \"$ward_path\" ]; then set -- \"$@\" \"--path=$ward_path\"; fi\n  done <<WARD_PUSHED\n$(git -c core.quotePath=false diff --name-only --diff-filter=ACMR --relative '@{upstream}...HEAD' 2>/dev/null)\nWARD_PUSHED\n  ward check --profile pre-push --format json \"$@\"\n)";

impl HookSection {
    pub fn new(project_path: &str) -> Result<HookSection, String> {
        if project_path.contains(['\'', '\n', '\r']) {
            return Err(format!("Cannot install quality hooks: the project path '{}' contains a quote or line break.", project_path.trim()));
        }
        Ok(HookSection { project_path: project_path.to_owned() })
    }

    pub fn start(&self) -> String {
        if self.project_path.is_empty() { START_MARKER.to_owned() } else { format!("{START_MARKER} {}", self.project_path) }
    }

    pub fn end(&self) -> String {
        if self.project_path.is_empty() { END_MARKER.to_owned() } else { format!("{END_MARKER} {}", self.project_path) }
    }

    pub fn render(&self, profile: &str) -> String {
        let push = profile == "pre-push";
        let check = if push { PUSHED } else { STAGED };
        if self.project_path.is_empty() {
            return format!("{}\nif ! {check}; then\n  exit 1\nfi\n{}\n", self.start(), self.end());
        }
        let quoted = format!("'{}'", self.project_path);
        let changed = if push { format!("! git rev-parse --verify --quiet '@{{upstream}}' >/dev/null || ! git diff --quiet '@{{upstream}}...HEAD' -- {quoted}") } else { format!("! git diff --cached --quiet -- {quoted}") };
        format!("{}\nif {changed}; then\n  if ! (cd \"$(git rev-parse --show-toplevel)\"/{quoted} && {check}); then\n    exit 1\n  fi\nfi\n{}\n", self.start(), self.end())
    }

    /// Refuses a hook whose markers of this project are not exactly one pair, or absent.
    pub fn reject_malformed(&self, path: &Path, content: &str) -> Result<(), String> {
        let count = |marker: &str| content.lines().filter(|line| *line == marker).count();
        let (starts, ends) = (count(&self.start()), count(&self.end()));
        if (starts, ends) != (0, 0) && (starts, ends) != (1, 1) {
            return Err(format!("Malformed or duplicate Ward quality-hook markers in {}", path.display()));
        }
        Ok(())
    }

    pub fn contained_in(&self, content: &str) -> bool {
        line_index(content, &self.start()).is_some()
    }

    /// The hook with this section replaced, or inserted after the shebang line.
    pub fn update(&self, original: &str, profile: &str) -> String {
        let body = self.render(profile);
        if let Some(start) = line_index(original, &self.start()) {
            return format!("{}{body}{}", &original[..start], &original[self.section_end(original, start)..]);
        }
        match original.starts_with("#!").then(|| original.find('\n')).flatten() {
            Some(end) => format!("{}{body}{}", &original[..=end], &original[end + 1..]),
            None => format!("{body}{original}"),
        }
    }

    /// The hook without this section, and without the blank line it leaves at the start.
    pub fn remove_from(&self, content: &str) -> String {
        let start = line_index(content, &self.start()).unwrap_or_default();
        let result = format!("{}{}", &content[..start], &content[self.section_end(content, start)..]);
        result.strip_prefix('\n').map_or(result.clone(), str::to_owned)
    }

    fn section_end(&self, content: &str, start: usize) -> usize {
        let end_marker = self.end();
        let mut end = line_index(&content[start..], &end_marker).map_or(content.len(), |index| start + index + end_marker.len());
        if content[end..].starts_with('\n') {
            end += 1;
        }
        end
    }
}

/// The byte index of `marker` as a whole line of `content`.
fn line_index(content: &str, marker: &str) -> Option<usize> {
    content.match_indices(marker).map(|(index, _)| index).find(|&index| {
        let after = index + marker.len();
        (index == 0 || content.as_bytes()[index - 1] == b'\n') && (after == content.len() || content.as_bytes()[after] == b'\n')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_goes_after_the_shebang_and_leaves_the_rest_when_removed() {
        let section = HookSection::new("").unwrap_or_else(|message| panic!("{message}"));
        let hook = section.update("#!/bin/sh\necho mine\n", "pre-commit");
        assert!(hook.starts_with("#!/bin/sh\n# ward-owned: quality-hooks v1 begin\nif ! (\n") && hook.ends_with("# ward-owned: quality-hooks v1 end\necho mine\n"));
        assert_eq!(section.update(&hook, "pre-commit"), hook);
        assert_eq!(section.remove_from(&hook), "#!/bin/sh\necho mine\n");
        assert!(section.reject_malformed(Path::new("h"), &format!("{hook}{}\n", section.start())).is_err());
        assert!(HookSection::new("a'b").is_err());
        assert_eq!(HookPlacement::shared("./hooks/../.githooks/", false).map(|placement| placement.shared_folder), Ok(Some(".githooks".to_owned())));
        assert!(HookPlacement::shared(".git/hooks", false).is_err() && HookPlacement::shared("../x", false).is_err() && HookPlacement::shared("/x", false).is_err());
    }
}
