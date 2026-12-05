//! The baseline commit of `openapi-diff` and `openapi-compat`, or why a gate stops without comparing.

use super::ports::RevisionFiles;
use crate::domain::gate::GateStatus;
use std::path::Path;

const HEAD: &str = "HEAD";

/// The revision a diff gate compares with, or why it stops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Baseline {
    /// Compare with this commit.
    At(String),
    /// Stop with this status and summary; the reason is for the log.
    Stop { status: GateStatus, summary: String, reason: &'static str },
}

fn stop(status: GateStatus, summary: &str, reason: &'static str) -> Baseline {
    Baseline::Stop { status, summary: summary.to_owned(), reason }
}

/// How a diff gate finds its baseline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaselineKind {
    /// The last commit, for comparing uncommitted edits.
    LastCommit,
    /// The merge base of `HEAD` and the ref, or the first parent when `HEAD` is that merge base.
    BaseBranch(String),
}

impl BaselineKind {
    /// The baseline in `root`.
    pub fn resolve(&self, revisions: &dyn RevisionFiles, root: &Path) -> Baseline {
        match self {
            BaselineKind::LastCommit => last_commit(revisions, root),
            BaselineKind::BaseBranch(base) => base_branch(revisions, root, base),
        }
    }
}

fn last_commit(revisions: &dyn RevisionFiles, root: &Path) -> Baseline {
    revisions.resolve(root, HEAD).map_or_else(
        || stop(GateStatus::Passed, "No baseline: the repository has no commits yet, so the spec is new.", "no-head"),
        Baseline::At,
    )
}

fn base_branch(revisions: &dyn RevisionFiles, root: &Path, base: &str) -> Baseline {
    let head = revisions.resolve(root, HEAD);
    let merge_base = revisions.merge_base(root, base, HEAD);
    let (Some(head), Some(merge_base)) = (head, merge_base) else {
        return stop(
            GateStatus::Failed,
            &format!("No merge base between HEAD and {base}: fetch the base branch history (for example, a full-depth CI checkout)."),
            "no-merge-base",
        );
    };
    if merge_base != head {
        return Baseline::At(merge_base);
    }
    revisions.resolve(root, &format!("{head}^1")).map_or_else(
        || stop(GateStatus::Passed, "No earlier revision to compare with: HEAD is the first commit.", "no-parent"),
        Baseline::At,
    )
}
