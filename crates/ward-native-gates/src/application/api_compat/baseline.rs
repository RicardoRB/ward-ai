//! The revision the gate compares with: the configured base or the latest release before `HEAD`.

use crate::domain::api_compat::{RevisionFiles, highest};
use std::path::Path;

const HEAD: &str = "HEAD";
const HINT: &str = "Fetch tags and history or set 'base' in [checks.api-compat].";
const ABBREVIATION: usize = 12;

/// A ref and the commit it names.
pub(super) struct Baseline {
    pub reference: String,
    pub commit: String,
}

pub(super) fn resolve(
    revisions: &dyn RevisionFiles,
    root: &Path,
    base: Option<&str>,
) -> Result<Baseline, String> {
    let head = revisions.resolve(root, HEAD).ok_or_else(|| {
        format!("api-compat needs a Git repository with a commit, and {} has none.", root.display())
    })?;
    let baseline = match base {
        Some(base) => configured(revisions, root, base)?,
        None => latest_release(revisions, root, &head)?,
    };
    let short: String = baseline.commit.chars().take(ABBREVIATION).collect();
    log::info!("event=api-compat-baseline ref={} commit={short}", baseline.reference);
    Ok(baseline)
}

fn configured(revisions: &dyn RevisionFiles, root: &Path, base: &str) -> Result<Baseline, String> {
    let commit = revisions
        .resolve(root, base)
        .ok_or_else(|| format!("The base ref '{base}' of api-compat names no commit. {HINT}"))?;
    Ok(Baseline { reference: base.to_owned(), commit })
}

fn latest_release(revisions: &dyn RevisionFiles, root: &Path, head: &str) -> Result<Baseline, String> {
    let at_head = revisions.tags_at(root, head);
    let before: Vec<String> = revisions
        .tags_reachable_from(root, head)
        .into_iter()
        .filter(|name| !at_head.contains(name))
        .collect();
    let Some(tag) = highest(&before) else {
        let clone = if revisions.is_shallow(root) { " The repository is a shallow clone." } else { "" };
        return Err(format!("api-compat found no release tag (such as v1.2.3) before HEAD.{clone} {HINT}"));
    };
    let commit = revisions
        .resolve(root, &format!("refs/tags/{tag}"))
        .ok_or_else(|| format!("The release tag {tag} names no commit."))?;
    Ok(Baseline { reference: tag.to_owned(), commit })
}
