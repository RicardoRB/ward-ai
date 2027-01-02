//! Suppressions of warnings.
use crate::domain::checks::finder_checks::{Find, Hit, all_descendants};
use ward_analysis_engine::domain::check::text;

/// A `@SuppressWarnings` annotation or a `NOPMD` comment.
pub const UNNECESSARY_WARNING_SUPPRESSION: Find = |root, _| {
    let mut hits = Vec::new();
    for node in all_descendants(root) {
        let comment = node.kind == "comment";
        let body = if comment {
            node.fields.get("text").cloned().unwrap_or_default()
        } else {
            text(node)
        };
        let reported = if comment {
            !body.starts_with("/**") && body.contains("NOPMD")
        } else {
            node.kind == "annotation" && body.contains("SuppressWarnings")
        };
        if reported {
            hits.push(Hit::with(node.span, body));
        }
    }
    hits
};
