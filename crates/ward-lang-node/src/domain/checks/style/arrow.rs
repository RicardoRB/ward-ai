//! The check of function expressions passed as callbacks, a port of ESLint's prefer-arrow-callback.

use super::tree::{code as parts, raw_text};
use crate::domain::syntax::text;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The head of a function expression: the optional generator star and the optional name.
static FUNCTION: LazyLock<JavaRegex> = LazyLock::new(|| {
    JavaRegex::new("^(?:async)?function(\\*)?([A-Za-z_$][\\w$]*)?\\(").expect("the head pattern")
});

const ANONYMOUS: &str = "anonymousFunction";
const CALLEE_PARTS: usize = 2;
const MEMBER_PARTS: usize = 3;

/// Reports each function expression passed directly as a call argument that an arrow function
/// could replace. Generators, functions that use `arguments`, `super` or `new.target`, and named
/// functions that refer to their own name are left alone; the options decide the named and the
/// `this` cases.
#[derive(Debug, Clone)]
pub struct ArrowCallbackCheck {
    allow_named_functions: bool,
    allow_unbound_this: bool,
    message: String,
}

/// What a function uses in its own scope; nested non-arrow functions own their own.
#[derive(Default)]
struct Uses {
    this_used: bool,
    arguments: bool,
    super_or_meta: bool,
}

/// The texts of every childless node under `node`, comments included.
fn all_leaves<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t str>) {
    if node.children.is_empty() {
        out.push(raw_text(node));
        return;
    }
    for child in &node.children {
        all_leaves(child, out);
    }
}

/// Whether the name of a named function is used inside its own body.
fn references_itself(function: &SyntaxNode, name: &str) -> bool {
    let mut leaves = Vec::new();
    all_leaves(function, &mut leaves);
    leaves.iter().filter(|leaf| **leaf == name).count() > 1
}

/// A declaration or a function expression binds its own `this`; an arrow does not.
fn nested_function(node: &SyntaxNode) -> bool {
    if node.kind == "functionDeclaration" {
        return true;
    }
    if node.kind != ANONYMOUS {
        return false;
    }
    let text = text(node);
    text.starts_with("function") || text.starts_with("asyncfunction")
}

fn collect_own<'t>(node: &'t SyntaxNode, tokens: &mut Vec<&'t str>, root: bool) {
    if !root && nested_function(node) {
        return;
    }
    if node.children.is_empty() {
        tokens.push(raw_text(node));
        return;
    }
    for child in &node.children {
        collect_own(child, tokens, false);
    }
}

fn own_uses(function: &SyntaxNode) -> Uses {
    let mut tokens = Vec::new();
    // A named function expression holds its declaration, which is the function itself.
    let own = match function.children.as_slice() {
        [declaration] if declaration.kind == "functionDeclaration" => declaration,
        _ => function,
    };
    collect_own(own, &mut tokens, true);
    let mut uses = Uses::default();
    for (i, token) in tokens.iter().enumerate() {
        uses.this_used |= *token == "this";
        uses.arguments |= *token == "arguments";
        let meta = *token == "target" && i >= 2 && tokens[i - 1] == "." && tokens[i - 2] == "new";
        uses.super_or_meta |= *token == "super" || meta;
    }
    uses
}

/// The function expression of a `singleExpression` that holds only the function.
fn function_of(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let parts = parts(expression);
    (parts.len() == 1 && parts[0].kind == ANONYMOUS).then(|| parts[0])
}

/// The function of `function (...) {...}.bind(this)` when the argument is that call.
fn bound_this(argument: &SyntaxNode) -> Option<&SyntaxNode> {
    let call = parts(argument);
    if call.len() != CALLEE_PARTS || call[1].kind != "arguments" || text(call[1]) != "(this)" {
        return None;
    }
    let member = parts(call[0]);
    if member.len() != MEMBER_PARTS || text(member[2]) != "bind" {
        return None;
    }
    function_of(member[0])
}

impl ArrowCallbackCheck {
    /// The check with its two options and the message.
    #[must_use]
    pub const fn new(
        allow_named_functions: bool,
        allow_unbound_this: bool,
        message: String,
    ) -> Self {
        Self {
            allow_named_functions,
            allow_unbound_this,
            message,
        }
    }

    fn visit(&self, node: &SyntaxNode, found: &mut Vec<RuleMatch>) {
        if node.kind == "argument" {
            let argument = parts(node)
                .into_iter()
                .find(|part| part.kind == "singleExpression");
            if let Some(found_match) = argument.and_then(|argument| self.callback(argument)) {
                found.push(found_match);
            }
        }
        for child in &node.children {
            self.visit(child, found);
        }
    }

    fn callback(&self, argument: &SyntaxNode) -> Option<RuleMatch> {
        if let Some(direct) = function_of(argument) {
            return self.report(direct, false);
        }
        bound_this(argument).and_then(|bound| self.report(bound, true))
    }

    fn report(&self, function: &SyntaxNode, bound: bool) -> Option<RuleMatch> {
        let head = FUNCTION.captures(&text(function))?;
        if head.get(1).is_some() || self.skipped_name(function, head.get(2)) {
            return None;
        }
        if self.skipped_uses(function, bound) {
            return None;
        }
        Some(RuleMatch::at(function.span, self.message.clone()))
    }

    fn skipped_name(&self, function: &SyntaxNode, name: Option<&str>) -> bool {
        name.is_some_and(|name| self.allow_named_functions || references_itself(function, name))
    }

    fn skipped_uses(&self, function: &SyntaxNode, bound: bool) -> bool {
        let uses = own_uses(function);
        uses.arguments || uses.super_or_meta || !bound && self.allow_unbound_this && uses.this_used
    }
}

impl RuleCheck for ArrowCallbackCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        self.visit(root, &mut found);
        found
    }
}
