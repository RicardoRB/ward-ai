//! What a control-flow block does: variable accesses, call sites and the edges between blocks.

use super::span::Span;
use super::syntax::SyntaxNode;

/// How a variable is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AccessKind {
    /// The variable is declared.
    Declare,
    /// The variable is assigned.
    Write,
    /// The variable is a parameter.
    Parameter,
    /// The variable is read.
    Read,
    /// A nested function captures the variable.
    Capture,
}

/// A use of a variable in a block.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VariableAccess {
    /// The variable.
    pub name: String,
    /// How it is used.
    pub kind: AccessKind,
    /// Where it is used.
    pub span: Span,
    /// Where it is declared.
    pub declaration: Span,
}

/// The kind of a recorded site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FlowSiteKind {
    /// A call.
    Call,
    /// A read of a member.
    MemberRead,
    /// A write of a member: argument 0 is the value. A write under a key that is an expression
    /// (`a[key] = value`) also has the key as argument 1, and only a sink reads it.
    MemberWrite,
    /// A parameter.
    Parameter,
    /// A string built from parts.
    StringBuild,
    /// A literal.
    Literal,
    /// A part of a query.
    QueryPart,
    /// A content type.
    ContentType,
    /// A validated value.
    Validated,
}

/// The annotation of a call whose value is taken only as the success value of its result (`f()?`), so
/// that a method whose tainted returns are all errors gives it no taint.
pub const SUCCESS_VALUE: &str = "ward:success-value";

/// The annotation of a call whose value is taken only as the error value of its result, so that a
/// method whose tainted returns are all success values gives it no taint.
pub const ERROR_VALUE: &str = "ward:error-value";

/// The start of the annotation of a call that may be of a method of the project: what follows is the
/// type or module that the source names, or [`DECLARED_IN_SELF`]. When the project declares that
/// method there, the call is that method and no taint entry by name alone matches it.
pub const DECLARED_IN: &str = "ward:declared-in:";

/// What [`DECLARED_IN`] names for a call with no receiver but the enclosing type.
pub const DECLARED_IN_SELF: &str = "self";

/// The start of the annotation of a call of a receiver of unknown type whose chain the source starts
/// at a name, such as `Bundle` in `Bundle.module.url(..)`: what follows is that name. Unless the
/// project declares a type of the name, the receiver is not a value of a project type.
pub const STARTS_AT: &str = "ward:starts-at:";

/// The name of the site that marks a value that one half of a returned result comes from: the site's
/// qualifier is that half, its first annotation the half of the value it takes, its span the value.
pub const RESULT_VALUE: &str = "ward:result-value";

/// As [`RESULT_VALUE`], for a value that only says how the calls in it are taken.
pub const RESULT_TAKEN: &str = "ward:result-taken";

/// The name of the site that marks a value a method gives back without a `return`, such as the last
/// expression of a body; the site's span is that value, and it is in the block that computes it.
pub const RETURNED_VALUE: &str = "ward:returned-value";

/// A place in a block that a flow rule needs: a call, a member access, a literal.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FlowSite {
    /// What the site is.
    pub kind: FlowSiteKind,
    /// The name of the callee or member.
    pub name: String,
    /// The text before the name, empty when there is none.
    pub qualifier: String,
    /// The type of the receiver, when known.
    pub receiver_type: Option<String>,
    /// The annotations on the site.
    pub annotations: Vec<String>,
    /// The spans of the arguments.
    pub arguments: Vec<Span>,
    /// Where the site is.
    pub span: Span,
}

/// How control leaves a block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FlowEdgeKind {
    /// The next block.
    Normal,
    /// A branch taken when the condition holds.
    True,
    /// A branch taken when the condition does not hold.
    False,
    /// An exception.
    Exception,
}

impl FlowEdgeKind {
    /// The lowercase name the dump prints.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::True => "true",
            Self::False => "false",
            Self::Exception => "exception",
        }
    }
}

/// An edge to another block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FlowEdge {
    /// The id of the block the edge leads to.
    pub target: usize,
    /// How control takes the edge.
    pub kind: FlowEdgeKind,
}

/// Finds the variable accesses of a node, for a language that has them.
pub trait VariableAccesses {
    /// The accesses of `node`.
    fn of(&self, node: &SyntaxNode) -> Vec<VariableAccess>;
}

impl<F: Fn(&SyntaxNode) -> Vec<VariableAccess>> VariableAccesses for F {
    fn of(&self, node: &SyntaxNode) -> Vec<VariableAccess> {
        self(node)
    }
}

/// Finds the sites of a node, for a language that has them.
pub trait FlowSites {
    /// The sites of `node`.
    fn of(&self, node: &SyntaxNode) -> Vec<FlowSite>;
}

impl<F: Fn(&SyntaxNode) -> Vec<FlowSite>> FlowSites for F {
    fn of(&self, node: &SyntaxNode) -> Vec<FlowSite> {
        self(node)
    }
}
