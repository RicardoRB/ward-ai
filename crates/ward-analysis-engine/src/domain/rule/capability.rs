//! What a language frontend can give to a rule.

/// What a rule needs from its frontend; it runs only where the frontend provides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RuleCapability {
    /// The concrete syntax tree of a unit.
    Syntax,
    /// Declared symbols and their scopes.
    Symbols,
    /// The lexical scopes of a unit and the declaration each name refers to.
    Scopes,
    /// Resolved types.
    Types,
    /// Control-flow graphs.
    Cfg,
    /// Data-flow facts.
    Dataflow,
    /// Taint flow across the files a unit depends on.
    Taint,
    /// The path and text of a file, with no tree and no language.
    Text,
}

impl RuleCapability {
    const ALL: [Self; 8] = [
        Self::Syntax,
        Self::Symbols,
        Self::Scopes,
        Self::Types,
        Self::Cfg,
        Self::Dataflow,
        Self::Taint,
        Self::Text,
    ];

    /// The capability a rule file names, whatever its case.
    #[must_use]
    pub fn by_key(key: &str) -> Option<Self> {
        let upper = key.to_ascii_uppercase();
        Self::ALL.into_iter().find(|c| c.name() == upper)
    }

    /// The upper-case name the Java enum has; it is part of the cache key.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Syntax => "SYNTAX",
            Self::Symbols => "SYMBOLS",
            Self::Scopes => "SCOPES",
            Self::Types => "TYPES",
            Self::Cfg => "CFG",
            Self::Dataflow => "DATAFLOW",
            Self::Taint => "TAINT",
            Self::Text => "TEXT",
        }
    }

    /// Whether the findings of a rule with this capability depend on the files around its unit.
    #[must_use]
    pub const fn reads_dependencies(self) -> bool {
        matches!(self, Self::Symbols | Self::Scopes | Self::Taint)
    }
}
