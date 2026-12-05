//! The history scan of the `secrets` gate: the lines every commit added, read with the same rules
//! as the working tree. A finding names the file, the line in that commit and the commit in its
//! message. The history is not cached.

use crate::domain::secrets::history::{GitHistory, HistoryPatch};
use crate::domain::secrets::{Allowlist, SecretRule, TextFile};

/// What the gate needs to scan the history.
pub struct History<'a> {
    pub git: &'a dyn GitHistory,
    /// An ISO date: only the commits made on or after that day.
    pub since: Option<String>,
    /// The `exclude-paths` globs; a patch to a file they match is not read.
    pub excluded: &'a [regex::Regex],
}

/// A match in a commit.
pub struct HistoryHit {
    pub path: String,
    pub rule: String,
    pub message: String,
    pub commit: String,
    /// 1-based line in the file as the commit left it; `0` for a rule that reads only the path.
    pub line: u32,
    pub column: u32,
}

/// A rule the regex engine gave up on in the patch of a commit.
pub struct HistoryGaveUp {
    pub path: String,
    pub rule: String,
    pub commit: String,
}

#[derive(Default)]
pub struct HistoryFindings {
    pub hits: Vec<HistoryHit>,
    pub gave_up: Vec<HistoryGaveUp>,
}

impl History<'_> {
    /// The matches of `rules` over every added line.
    ///
    /// # Errors
    /// Fails with the message when the history cannot be read.
    pub fn scan(&self, root: &std::path::Path, rules: &[SecretRule], global: &[Allowlist]) -> Result<HistoryFindings, String> {
        let mut found = HistoryFindings::default();
        let mut patches = 0_usize;
        self.git
            .patches(root, self.since.as_deref(), &mut |batch| {
                for patch in batch.iter().filter(|patch| !self.excluded.iter().any(|glob| glob.is_match(&patch.path))) {
                    patches += 1;
                    scan_patch(patch, rules, global, &mut found);
                }
            })
            .map_err(|unavailable| unavailable.0)?;
        log::debug!("event=secrets-history patches={patches} findings={}", found.hits.len());
        Ok(found)
    }
}

fn scan_patch(patch: &HistoryPatch, rules: &[SecretRule], global: &[Allowlist], found: &mut HistoryFindings) {
    let text = patch.lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>().join("\n") + "\n";
    let file = TextFile { path: patch.path.clone(), text };
    for rule in rules {
        let run = rule.run(&file, global);
        if run.over_budget {
            found.gave_up.push(HistoryGaveUp { path: patch.path.clone(), rule: rule.id.clone(), commit: patch.commit.clone() });
        }
        for hit in run.matches {
            let line = match hit.line {
                0 => 0,
                at => patch.lines.get(at as usize - 1).map_or(0, |added| added.number),
            };
            found.hits.push(HistoryHit { path: patch.path.clone(), rule: rule.id.clone(), message: rule.message.clone(), commit: patch.commit.clone(), line, column: hit.column });
        }
    }
}
