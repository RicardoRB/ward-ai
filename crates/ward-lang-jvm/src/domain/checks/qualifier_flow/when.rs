//! The `when` of a JSR-305 type qualifier annotation, and what a flow of values knows about it.

/// How sure an annotation is that a value has the qualifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum When {
    /// The value always has the qualifier.
    Always,
    /// The value may have it.
    Maybe,
    /// The value never has it.
    Never,
    /// Nothing is known.
    Unknown,
}

impl When {
    /// Reads a `when` from the text of an annotation value such as `When.NEVER`.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let name = text.rsplit('.').next().unwrap_or(text).to_uppercase();
        match name.as_str() {
            "ALWAYS" => Some(Self::Always),
            "MAYBE" => Some(Self::Maybe),
            "NEVER" => Some(Self::Never),
            "UNKNOWN" => Some(Self::Unknown),
            _ => None,
        }
    }
}

/// What a flow knows about a qualifier: always present, never present or unknown. A value a flow
/// says nothing about has no entry, which stands for the top of the lattice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Flow {
    /// Always has the qualifier.
    Always,
    /// Never has it.
    Never,
    /// May or may not.
    Unknown,
}

impl Flow {
    /// The flow that a `when` stands for.
    pub(super) const fn of(when: When) -> Self {
        match when {
            When::Always => Self::Always,
            When::Never => Self::Never,
            When::Maybe | When::Unknown => Self::Unknown,
        }
    }

    /// Joins two flows: equal flows stay, different flows become unknown.
    pub(super) fn meet(self, other: Self) -> Self {
        if self == other { self } else { Self::Unknown }
    }

    /// Whether what flows forward conflicts with what the code later requires.
    pub(super) fn conflict(strict: bool, forward: Self, backward: Self) -> bool {
        if backward == Self::Unknown || forward == backward {
            return false;
        }
        strict
            || forward == Self::Always && backward == Self::Never
            || forward == Self::Never && backward == Self::Always
    }

    /// Whether a source of `when` cannot satisfy a requirement of `needed`.
    pub(super) fn source_conflicts(strict: bool, needed: Self, when: When) -> bool {
        if strict {
            return needed == Self::Always && when != When::Always
                || needed == Self::Never && when != When::Never;
        }
        needed == Self::Always && matches!(when, When::Never | When::Maybe)
            || needed == Self::Never && matches!(when, When::Always | When::Maybe)
    }
}

#[cfg(test)]
mod tests {
    use super::{Flow, When};

    #[test]
    fn reads_and_joins() {
        assert_eq!(When::parse("When.NEVER"), Some(When::Never));
        assert_eq!(When::parse("maybe"), Some(When::Maybe));
        assert_eq!(When::parse("When.SOMETIMES"), None);
        assert_eq!(Flow::Always.meet(Flow::Never), Flow::Unknown);
        assert!(Flow::conflict(false, Flow::Always, Flow::Never));
        assert!(!Flow::conflict(false, Flow::Unknown, Flow::Never));
        assert!(Flow::conflict(true, Flow::Unknown, Flow::Never));
        assert!(Flow::source_conflicts(false, Flow::Always, When::Maybe));
        assert!(!Flow::source_conflicts(false, Flow::Always, When::Unknown));
        assert!(Flow::source_conflicts(true, Flow::Always, When::Unknown));
    }
}
