//! The port to the conditional compilation of a C# file: its directives, the value of a
//! condition and the tree of the branches that a set of symbols selects.

use ward_analysis_api::domain::ir::SyntaxNode;

/// A directive that decides which lines a build compiles, at the byte of its `#`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directive {
    pub start: usize,
    pub kind: DirectiveKind,
}

/// What a directive does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DirectiveKind {
    If(String),
    Elif(String),
    Else,
    Endif,
    Define(String),
    Undefine(String),
}

/// The conditional compilation of C# text.
pub trait ConditionalCode: Send + Sync {
    /// Every directive of `text`, also in branches that are not compiled.
    fn directives(&self, text: &str) -> Vec<Directive>;

    /// The value of `condition` where `symbol` says whether a symbol is defined, none for one it
    /// cannot tell; none when the value depends on such a symbol.
    fn evaluate(&self, condition: &str, symbol: &dyn Fn(&str) -> Option<bool>) -> Option<bool>;

    /// The tree of `text` compiled with `symbols` defined, none when it does not parse.
    fn tree(&self, text: &str, symbols: &[String]) -> Option<SyntaxNode>;
}
