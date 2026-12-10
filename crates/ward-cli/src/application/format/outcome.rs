//! What formatting decided for one file.

/// The result of formatting one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The file already has the layout and the formatting Ward wants.
    Unchanged,
    /// The file needs formatting; nothing was written.
    NeedsFormatting,
    /// The file was rewritten.
    Written,
    /// The formatter or its safety checks refused the file; nothing was written.
    Refused,
    /// The file could not be read or written.
    Failed,
}

impl Verdict {
    /// The name in the JSON report: lower case with dashes.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::NeedsFormatting => "needs-formatting",
            Self::Written => "written",
            Self::Refused => "refused",
            Self::Failed => "failed",
        }
    }

    /// Whether the file blocks the run: a refused or unreadable file is an error.
    #[must_use]
    pub const fn is_broken(self) -> bool {
        matches!(self, Self::Refused | Self::Failed)
    }
}

/// What formatting decided for one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatFileOutcome {
    /// The path relative to the project root, with `/` separators.
    pub path: String,
    pub verdict: Verdict,
    /// The first line that differs, from one, or zero when no line applies.
    pub line: usize,
    /// The message for the user, or empty.
    pub reason: String,
}

impl FormatFileOutcome {
    pub(super) fn new(path: &str, verdict: Verdict, line: usize, reason: &str) -> Self {
        Self {
            path: path.to_owned(),
            verdict,
            line,
            reason: reason.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_verdict_has_its_json_name_and_only_refusals_and_failures_break_the_run() {
        let all = [
            (Verdict::Unchanged, "unchanged", false),
            (Verdict::NeedsFormatting, "needs-formatting", false),
            (Verdict::Written, "written", false),
            (Verdict::Refused, "refused", true),
            (Verdict::Failed, "failed", true),
        ];
        for (verdict, id, broken) in all {
            assert_eq!((verdict.id(), verdict.is_broken()), (id, broken));
        }
    }
}
