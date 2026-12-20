//! Whether a value that reaches a sink is safe, as `NodeSafeValues`, `NodeNumericShapes`,
//! `NodeUrlHosts`, `NodeTemplates` and `NodeSinkValues` decide it: literals, numbers, and
//! variables whose every reaching assignment is safe.

use super::shapes::{argument_values, is_parenthesized_list, parenthesized_values};
use super::syntax::unwrap;
use super::program::NodeProgramData;
use super::markup::is_numeric_type;
use super::value_flow::{NodeValueFlow, Visiting};
use crate::domain::syntax::{first_of, parts, text};
use std::cell::Cell;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{ControlFlowGraph, SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RelatedFile;
use ward_analysis_engine::domain::regex::Builtin;
use super::{BINARY_PARTS, NEW_PARTS};

const SINGLE: &str = "singleExpression";
const MAX_DEPTH: usize = 12;
/// How deep the program-data analysis may ask itself back through a fallback.
const MAX_NESTING: usize = 3;
const JOINING: [&str; 4] = ["&&", "||", "??", "+"];
const NUMERIC_MEMBERS: [&str; 3] = ["length", "byteLength", "size"];
const NUMERIC_OPERATORS: [&str; 20] = [
    "|",
    "&",
    "^",
    "<<",
    ">>",
    ">>>",
    "*",
    "/",
    "%",
    "**",
    "-",
    "<",
    ">",
    "<=",
    ">=",
    "==",
    "!=",
    "===",
    "!==",
    "instanceof",
];
const UNARY: [&str; 6] = ["+", "-", "~", "!", "typeof", "void"];
const HOST_END: &str = "/?#:";
const BRACKETS: &str = "[]";
const SCHEME: &str = "://";

/// `name = 'host'` (`group 2` is set only for a loopback or reserved host).
static DECLARED_HOST: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new("([A-Za-z_$][\\w$]*)(?::[^=]+)?=(?:['\"`]((?:localhost|127\\.0\\.0\\.1|\\[?::1\\]?|example\\.(?:com|org|net)|[\\w.-]+\\.test))['\"`])?.*")
});
/// `[a,b]=await helper.getLoopbackHost()`.
static LOOPBACK_HELPER: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new("\\[([A-Za-z_$][\\w$]*(?:,[A-Za-z_$][\\w$]*)*)\\]=(?:await)?(?:[\\w$]+\\.)*get(?:Loopback|Localhost)\\w*\\([^()]*\\)")
});
static IDENTIFIER: LazyLock<Builtin> = LazyLock::new(|| Builtin::new("[A-Za-z_$][\\w$]*"));
static ADDRESS_CALL: LazyLock<Builtin> = LazyLock::new(|| Builtin::new(".*\\.address\\(\\)"));
/// A call that starts a server of this machine for the code to talk to: `x.address()` of a Node
/// server, or the local worker that a worker test starts for itself.
static LOCAL_SERVER_START: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("(?:await)?unstable_dev\\([\\s\\S]*\\)"));
static NUMERIC_CALL: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("(?:Number|BigInt|parseInt|parseFloat|Boolean|Number\\.\\w+|Math\\.\\w+|Date\\.now)"));
static NUMERIC_METHOD: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new(".*\\.(?:toFixed|toPrecision|toExponential)"));

/// What a safe value is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SafeMode {
    /// A value safe in markup: a literal, a number, or a join of safe values.
    Markup,
    /// A host safe in a URL: a literal, or the address of a local server.
    LocalHost,
}

/// Decides whether values of one unit are safe, over the graphs of its bodies.
pub(crate) struct NodeSafeValues<'g> {
    pub(super) flow: NodeValueFlow<'g>,
    pub(super) mode: SafeMode,
    /// The tree of the unit, which the checks of declared types and guards read.
    pub(super) root: Option<&'g SyntaxNode>,
    /// The program data of the unit and the files it depends on, when the check reads them.
    data: Option<NodeProgramData<'g>>,
    nesting: Cell<usize>,
}

impl<'g> NodeSafeValues<'g> {
    /// The safe values of `mode` over `graphs`.
    pub(crate) fn new(graphs: &'g [ControlFlowGraph], mode: SafeMode) -> Self {
        Self {
            flow: NodeValueFlow::new(graphs),
            mode,
            root: None,
            data: None,
            nesting: Cell::new(0),
        }
    }

    /// The markup values over `graphs` that also accept the data the program wrote: constants
    /// reached through names, parameters and loops, in `unit` and in the `related` files it
    /// imports.
    pub(crate) fn with_program(
        graphs: &'g [ControlFlowGraph],
        unit: &'g SourceUnit,
        root: &'g SyntaxNode,
        related: &'g [Arc<RelatedFile>],
    ) -> Self {
        Self {
            root: Some(root),
            data: Some(NodeProgramData::new(unit, root, related)),
            ..Self::new(graphs, SafeMode::Markup)
        }
    }

    /// Whether `value` is safe.
    pub(crate) fn is_safe(&self, value: &SyntaxNode) -> bool {
        self.safe(value, &mut HashSet::new(), 0)
    }

    /// Whether `url` is a template whose host is made only of safe values, or of a name in
    /// `loopbacks`.
    pub(crate) fn is_local_url(&self, url: &SyntaxNode, loopbacks: &HashSet<String>) -> bool {
        UrlHosts::default().host_is_local(url, &|value| {
            loopbacks.contains(&text(value)) || self.is_safe(value)
        })
    }

    fn safe(&self, node: &SyntaxNode, visiting: &mut Visiting, depth: usize) -> bool {
        self.plain(node, visiting, depth) || self.program_data(node)
    }

    fn program_data(&self, node: &SyntaxNode) -> bool {
        let Some(data) = self.data.as_ref().filter(|_| self.nesting.get() < MAX_NESTING) else {
            return false;
        };
        self.nesting.set(self.nesting.get() + 1);
        let holds = data.holds(node, &|value| self.plain(value, &mut HashSet::new(), 0));
        self.nesting.set(self.nesting.get() - 1);
        holds
    }
}

/// Reading the shape of an expression.
impl<'g> NodeSafeValues<'g> {
    fn plain(&self, node: &SyntaxNode, visiting: &mut Visiting, depth: usize) -> bool {
        let value = unwrap(node);
        let inner = parts(value);
        if depth > MAX_DEPTH || value.kind != SINGLE {
            return false;
        }
        match inner.len() {
            1 => self.single(inner[0], value, visiting, depth),
            2 => self.two_parts(&inner, visiting, depth),
            3 => self.binary(&inner, visiting, depth),
            5 => {
                self.safe(inner[2], visiting, depth + 1) && self.safe(inner[4], visiting, depth + 1)
            }
            _ => false,
        }
    }

    fn single(
        &self,
        part: &SyntaxNode,
        value: &SyntaxNode,
        visiting: &mut Visiting,
        depth: usize,
    ) -> bool {
        if part.kind == "literal" {
            return template_of(value).is_none_or(|template| {
                parts(template)
                    .into_iter()
                    .filter_map(template_expression)
                    .all(|expression| self.safe(expression, visiting, depth + 1))
            });
        }
        let test = |node: &SyntaxNode, visiting: &mut Visiting, depth: usize| {
            self.safe(node, visiting, depth)
        };
        IDENTIFIER.is_whole_match(&text(value))
            && (self.is_numeric_name(value)
                || self
                .flow
                .all_assigned(value, visiting, depth, &test, self.mode == SafeMode::Markup))
    }

    fn two_parts(&self, inner: &[&SyntaxNode], visiting: &mut Visiting, depth: usize) -> bool {
        if text(inner[1]) == "!" {
            return self.safe(inner[0], visiting, depth + 1);
        }
        if text(inner[0]) == "await" {
            return self.safe(inner[1], visiting, depth + 1);
        }
        self.mode == SafeMode::Markup && unary_or_call(inner)
    }

    fn binary(&self, inner: &[&SyntaxNode], visiting: &mut Visiting, depth: usize) -> bool {
        let operator = text(inner[1]);
        if self.mode == SafeMode::Markup && numeric_operator(&operator) {
            return true;
        }
        if JOINING.contains(&operator.as_str()) {
            return self.safe(inner[0], visiting, depth + 1)
                && self.safe(inner[2], visiting, depth + 1);
        }
        if operator == "as" {
            return (self.mode == SafeMode::Markup && is_numeric_type(&text(inner[2])))
                || self.safe(inner[0], visiting, depth + 1);
        }
        if operator != "." {
            return false;
        }
        let name = text(inner[2]);
        match self.mode {
            SafeMode::Markup => numeric_member(&name),
            SafeMode::LocalHost => name == "address" && self.origin(inner[0], visiting, depth + 1),
        }
    }

    /// Whether `node` is the result of a server's `address()`, through casts and variables.
    fn origin(&self, node: &SyntaxNode, visiting: &mut Visiting, depth: usize) -> bool {
        let value = unwrap(node);
        let inner = parts(value);
        let source = text(value);
        if depth > MAX_DEPTH || value.kind != SINGLE {
            return false;
        }
        if inner.len() == BINARY_PARTS && text(inner[1]) == "as" {
            return self.origin(inner[0], visiting, depth + 1);
        }
        if inner.len() == 2 {
            return ADDRESS_CALL.is_whole_match(&source) || LOCAL_SERVER_START.is_whole_match(&source);
        }
        let test = |node: &SyntaxNode, visiting: &mut Visiting, depth: usize| {
            self.origin(node, visiting, depth)
        };
        IDENTIFIER.is_whole_match(&source)
            && self.flow.all_assigned(value, visiting, depth, &test, false)
    }
}

/// The names the file declares once, as a string of a loopback or reserved host, so that a URL
/// built from one of them stays on this machine or reaches no real host.
// shortcut: a later assignment to the name is not seen, upgrade when a rule needs it.
pub(crate) fn loopback_names(root: &SyntaxNode) -> HashSet<String> {
    let mut found = Vec::new();
    declarations_of(root, &mut found);
    let mut counts = std::collections::HashMap::new();
    for (name, _) in &found {
        *counts.entry(name.clone()).or_insert(0_usize) += 1;
    }
    let mut names: HashSet<String> = found
        .into_iter()
        .filter(|(name, loopback)| *loopback && counts[name] == 1)
        .map(|(name, _)| name)
        .collect();
    loopback_destructured(root, &mut names);
    names
}

/// The names that `[a, b] = await helper.getLoopbackHost()` assigns: a helper that is named for
/// the loopback host gives one.
fn loopback_destructured(node: &SyntaxNode, names: &mut HashSet<String>) {
    if node.kind == SINGLE
        && let Some(found) = LOOPBACK_HELPER.whole_captures(&text(node))
    {
        names.extend(found.text(1).split(',').map(str::to_owned));
    }
    for child in &node.children {
        loopback_destructured(child, names);
    }
}

fn declarations_of(node: &SyntaxNode, found: &mut Vec<(String, bool)>) {
    if node.kind == "variableDeclaration"
        && let Some(declared) = DECLARED_HOST.whole_captures(&text(node))
    {
        found.push((declared.text(1).to_owned(), !declared.text(2).is_empty()));
    }
    for child in &node.children {
        declarations_of(child, found);
    }
}

/// Whether an operator gives a number or a boolean.
pub(super) fn numeric_operator(operator: &str) -> bool {
    NUMERIC_OPERATORS.contains(&operator)
}

/// Whether a member is a number: a length or a size.
pub(super) fn numeric_member(name: &str) -> bool {
    NUMERIC_MEMBERS.contains(&name)
}

/// A unary operation or a call whose result is a number or a boolean.
pub(super) fn unary_or_call(inner: &[&SyntaxNode]) -> bool {
    if UNARY.contains(&text(inner[0]).as_str()) {
        return true;
    }
    if inner[1].kind != "arguments" {
        return false;
    }
    let callee = text(inner[0]);
    NUMERIC_CALL.is_whole_match(&callee) || NUMERIC_METHOD.is_whole_match(&callee)
}

/// The template literal a `singleExpression` is.
pub(super) fn template_of(value: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = parts(value);
    if value.kind != SINGLE || inner.len() != 1 || inner[0].kind != "literal" {
        return None;
    }
    let literal = *parts(inner[0]).first()?;
    (literal.kind == "templateStringLiteral").then_some(literal)
}

/// The substitution of a template atom.
pub(super) fn template_expression(atom: &SyntaxNode) -> Option<&SyntaxNode> {
    if atom.kind != "templateStringAtom" {
        return None;
    }
    first_of(&parts(atom), SINGLE)
}

/// Reads the host of a template URL: after the scheme, its text may only be brackets until a
/// port, path, query or fragment ends it, and each substitution before that must be safe.
#[derive(Default)]
struct UrlHosts {
    scheme: String,
    ended: bool,
    expressions: bool,
}

impl UrlHosts {
    fn host_is_local(mut self, url: &SyntaxNode, safe: &dyn Fn(&SyntaxNode) -> bool) -> bool {
        let Some(template) = template_of(unwrap(url)) else {
            return false;
        };
        for atom in parts(template) {
            let accepted = match template_expression(atom) {
                Some(expression) => self.expression(expression, safe),
                None => self.text(atom),
            };
            if !accepted {
                return false;
            }
        }
        self.expressions
    }

    fn expression(&mut self, value: &SyntaxNode, safe: &dyn Fn(&SyntaxNode) -> bool) -> bool {
        if !self.scheme.contains(SCHEME) {
            return false;
        }
        if self.ended {
            return true;
        }
        self.expressions = true;
        safe(value)
    }

    fn text(&mut self, atom: &SyntaxNode) -> bool {
        let mut rest = text(atom).replace('`', "");
        if !self.scheme.contains(SCHEME) {
            self.scheme.push_str(&rest);
            rest = self.scheme.find(SCHEME).map_or_else(String::new, |at| {
                self.scheme[at + SCHEME.len()..].to_owned()
            });
        }
        for character in rest.chars() {
            if self.ended {
                break;
            }
            self.ended = HOST_END.contains(character);
            if !self.ended && !BRACKETS.contains(character) {
                return false;
            }
        }
        true
    }
}

/// The value an assignment or a call gives a sink: the right side of `=`, or the first or last
/// argument of a call.
pub(crate) fn sink_value(expression: &SyntaxNode, first: bool) -> Option<&SyntaxNode> {
    let inner = parts(expression);
    if inner.len() == BINARY_PARTS && text(inner[1]) == "=" {
        return Some(inner[2]);
    }
    if inner.len() == NEW_PARTS && text(inner[0]) == "new" && inner[2].kind == "arguments" {
        let values = argument_values(inner[2]);
        let argument = if first { values.first() } else { values.last() } ?;
        return Some(first_of(&parts(argument), SINGLE).unwrap_or(argument));
    }
    if inner.len() != 2 {
        return None;
    }
    let values = if inner[1].kind == "arguments" {
        argument_values(inner[1])
    } else if is_parenthesized_list(inner[1]) {
        parenthesized_values(inner[1])
    } else {
        Vec::new()
    };
    let argument = if first { values.first() } else { values.last() } ?;
    Some(first_of(&parts(argument), SINGLE).unwrap_or(argument))
}
