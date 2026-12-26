//! The checks of statements and their control flow.

use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, RuleCheck, leaf_text, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The node `level` steps above the innermost ancestor of `ancestors`.
fn up<'a>(ancestors: &[&'a SyntaxNode], level: usize) -> &'a SyntaxNode {
    ancestors[ancestors.len() - 1 - level]
}

fn has_child(node: &SyntaxNode, kind: &str) -> bool {
    node.children.iter().any(|child| child.kind == kind)
}

/// The match of each node of `kinds` whose ancestors `accepts`.
fn matches_where(
    root: &SyntaxNode,
    kinds: &[&str],
    accepts: impl Fn(&[&SyntaxNode]) -> bool,
    message: &str,
) -> Vec<RuleMatch> {
    visits(root, &|kind| kinds.contains(&kind))
        .into_iter()
        .filter(|visit| accepts(&visit.ancestors))
        .map(|visit| RuleMatch::at(visit.node.span, message.to_owned()))
        .collect()
}

/// Reports a `return`, `throw`, `break` or `continue` that leaves a `finally` block.
#[derive(Debug, Clone)]
pub struct UnsafeFinallyCheck {
    message: String,
}

const FINALLY_FUNCTIONS: [&str; 9] = [
    "functionDeclaration",
    "generatorFunctionDeclaration",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "generatorMethod",
    "methodDefinition",
    "constructorDeclaration",
    "getAccessor",
    "setAccessor",
];

impl UnsafeFinallyCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    /// Whether the jump leaves the `finally` block it is in. A `break` or `continue` whose target
    /// (the nearest loop or, for `break`, `switch`, or its label) is inside the block stays in it.
    fn leaves_finally(jump: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
        let label = label_of(jump).map(text);
        let is_break = jump.kind == "breakStatement";
        let is_continue = jump.kind == "continueStatement";
        for ancestor in ancestors.iter().rev() {
            let kind = ancestor.kind.as_str();
            if FINALLY_FUNCTIONS.contains(&kind) {
                return false;
            }
            if kind == "finallyProduction" {
                return true;
            }
            let targets_ancestor = match &label {
                Some(name) => kind == "labelledStatement" && label_of(ancestor).map(text).as_ref() == Some(name),
                None => (is_break || is_continue) && kind == "iterationStatement" || is_break && kind == "switchStatement",
            };
            if targets_ancestor {
                return false;
            }
        }
        false
    }
}

impl RuleCheck for UnsafeFinallyCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(
            root,
            &|kind| matches!(kind, "returnStatement" | "throwStatement" | "breakStatement" | "continueStatement"),
        )
        .into_iter()
        .filter(|visit| Self::leaves_finally(visit.node, &visit.ancestors))
        .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
        .collect()
    }
}

/// Reports a `return` in the callback of a `.finally(...)` call.
#[derive(Debug, Clone)]
pub struct FinallyReturnCheck {
    message: String,
}

const CALLBACK_FUNCTIONS: [&str; 3] = [
    "arrowFunctionDeclaration",
    "anonymousFunction",
    "functionDeclaration",
];
const CALL: &str = "singleExpression";
const CALL_WRAPPERS: [&str; 6] = [
    CALL,
    "anonymousFunction",
    "argument",
    "argumentList",
    "expressionSequence",
    "arguments",
];

impl FinallyReturnCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn in_finally_callback(ancestors: &[&SyntaxNode]) -> bool {
        let level = (0..ancestors.len())
            .find(|level| CALLBACK_FUNCTIONS.contains(&up(ancestors, *level).kind.as_str()))
            .unwrap_or(ancestors.len());
        for outer in level + 1..ancestors.len() {
            let node = up(ancestors, outer);
            if node.kind == CALL && has_child(node, "arguments") {
                return Self::is_finally_call(node);
            }
            if !CALL_WRAPPERS.contains(&node.kind.as_str()) {
                return false;
            }
        }
        false
    }

    fn is_finally_call(call: &SyntaxNode) -> bool {
        call.children
            .first()
            .is_some_and(|callee| callee.kind == CALL && text(callee).ends_with(".finally"))
    }
}

impl RuleCheck for FinallyReturnCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        matches_where(
            root,
            &["returnStatement"],
            Self::in_finally_callback,
            &self.message,
        )
    }
}

/// Reports the label of a labelled statement that is not a loop, unless the label is allowed.
#[derive(Debug, Clone)]
pub struct ConfusingLabelsCheck {
    allowed: BTreeSet<String>,
    message: String,
}

impl ConfusingLabelsCheck {
    /// The check, with the labels that may mark any statement.
    #[must_use]
    pub const fn new(allowed: BTreeSet<String>, message: String) -> Self {
        Self { allowed, message }
    }

    fn confusing(&self, labelled: &SyntaxNode) -> bool {
        let label = labelled.children.first().map(text).unwrap_or_default();
        !self.allowed.contains(&label) && !Self::loop_body(labelled)
    }

    fn loop_body(labelled: &SyntaxNode) -> bool {
        labelled
            .children
            .iter()
            .find(|child| child.kind == "statement")
            .and_then(|statement| statement.children.first())
            .is_some_and(|body| body.kind == "iterationStatement")
    }
}

impl RuleCheck for ConfusingLabelsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == "labelledStatement")
            .into_iter()
            .filter(|visit| self.confusing(visit.node))
            .filter_map(|visit| visit.node.children.first())
            .map(|label| RuleMatch::at(label.span, self.message.clone()))
            .collect()
    }
}

/// Whether only the `;` that guards a statement against a missing semicolon before it stands in
/// front of the statement on its line.
fn guarded(source: &[u16], item: &SyntaxNode) -> bool {
    let start = item.span.start_offset().min(source.len());
    let line_start = source[..start]
        .iter()
        .rposition(|unit| *unit == u16::from(b'\n'))
        .map_or(0, |at| at + 1);
    let before = String::from_utf16_lossy(&source[line_start..start]);
    matches!(before.trim(), "" | ";")
}

/// The line where a statement ends, not counting a terminating `;` that sits on a later line, as in
/// a statement that a leading `;` of the next line terminates.
fn statement_end_line(node: &SyntaxNode) -> usize {
    match node.children.as_slice() {
        [.., before, last] if last.kind == "eos" => statement_end_line(before),
        [.., last] => statement_end_line(last),
        [] => node.span.end_line(),
    }
}

/// Whether `node` is a bare `;`, which holds no statement of its own.
fn is_empty_statement(node: &SyntaxNode) -> bool {
    node.kind == "emptyStatement_" || matches!(node.children.as_slice(), [only] if is_empty_statement(only))
}

/// Reports a statement that starts on the line where the one before it ends; a bare `;` is no
/// statement.
#[derive(Debug, Clone)]
pub struct OneStatementPerLineCheck {
    message: String,
}

impl OneStatementPerLineCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(&self, source: &[u16], node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if matches!(node.kind.as_str(), "statementList" | "sourceElements") {
            let items = node
                .children
                .iter()
                .filter(|child| matches!(child.kind.as_str(), "statement" | "sourceElement"));
            let mut previous: Option<&SyntaxNode> = None;
            for item in items.filter(|item| !is_empty_statement(item)) {
                if previous.is_some_and(|p| item.span.start_line() == statement_end_line(p))
                    && !guarded(source, item)
                {
                    matches.push(RuleMatch::at(item.span, self.message.clone()));
                }
                previous = Some(item);
            }
        }
        for child in &node.children {
            self.collect(source, child, matches);
        }
    }
}

impl RuleCheck for OneStatementPerLineCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let source: Vec<u16> = unit.text().encode_utf16().collect();
        let mut matches = Vec::new();
        self.collect(&source, root, &mut matches);
        matches
    }
}

/// Reports a `return` with a value in the body of a constructor, not in a nested function.
#[derive(Debug, Clone)]
pub struct ConstructorReturnCheck {
    message: String,
}

const NESTED_BODIES: [&str; 6] = [
    "functionDeclaration",
    "anonymousFunction",
    "arrowFunctionDeclaration",
    "methodDefinition",
    "constructorDeclaration",
    "classDeclaration",
];

/// Whether `node` is a constructor: its own declaration, or a method named `constructor`.
fn is_constructor(node: &SyntaxNode) -> bool {
    node.kind == "constructorDeclaration"
        || node.kind == "methodDefinition"
        && node
            .children
            .iter()
            .any(|child| child.kind == "classElementName" && text(child) == "constructor")
}

impl ConstructorReturnCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if is_constructor(node) {
            for body in node.children.iter().filter(|c| c.kind == "functionBody") {
                self.returns(body, matches);
            }
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }

    fn returns(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        for child in &node.children {
            if child.kind == "returnStatement" && has_child(child, "expressionSequence") {
                matches.push(RuleMatch::at(child.span, self.message.clone()));
            } else if !NESTED_BODIES.contains(&child.kind.as_str()) {
                self.returns(child, matches);
            }
        }
    }
}

impl RuleCheck for ConstructorReturnCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}

/// Reports the `else` of an `if` whose branch always ends in a `return`; a `throw` is not a
/// return, so an `else` after it stays.
#[derive(Debug, Clone)]
pub struct ElseAfterJumpCheck {
    allow_else_if: bool,
    jumps: BTreeSet<String>,
    message: String,
}

const JUMP_WRAPPERS: [&str; 3] = ["statement", "block", "statementList"];

/// The children of `node` that are not comments.
fn code(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .filter(|child| child.kind != COMMENT_KIND)
        .collect()
}

/// The inner nodes among the code of `node`.
fn rules(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    code(node)
        .into_iter()
        .filter(|child| !child.children.is_empty())
        .collect()
}

impl ElseAfterJumpCheck {
    /// The check; with `allow_else_if` an `else if` is never reported, and only a branch that ends
    /// in one of the `jumps` statement kinds (`returnStatement`, `throwStatement`) counts.
    #[must_use]
    pub const fn new(allow_else_if: bool, jumps: BTreeSet<String>, message: String) -> Self {
        Self {
            allow_else_if,
            jumps,
            message,
        }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind == "ifStatement" {
            matches.extend(self.report(node));
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }

    fn report(&self, statement: &SyntaxNode) -> Option<RuleMatch> {
        let found = code(statement);
        let at = found.iter().position(|part| part.kind == "'else'")?;
        if at < 1 || at + 1 >= found.len() {
            return None;
        }
        let else_if = Self::only_rule(found[at + 1]).kind == "ifStatement";
        if else_if && self.allow_else_if || !self.always_jumps(found[at - 1]) {
            return None;
        }
        Some(RuleMatch::at(found[at].span, self.message.clone()))
    }

    fn only_rule(node: &SyntaxNode) -> &SyntaxNode {
        let mut current = node;
        loop {
            let inner = rules(current);
            if JUMP_WRAPPERS.contains(&current.kind.as_str()) && inner.len() == 1 {
                current = inner[0];
            } else {
                return current;
            }
        }
    }

    fn always_jumps(&self, statement: &SyntaxNode) -> bool {
        if self.jumps.contains(statement.kind.as_str()) {
            return true;
        }
        JUMP_WRAPPERS.contains(&statement.kind.as_str())
            && rules(statement)
                .last()
                .is_some_and(|last| self.always_jumps(last))
    }
}

impl RuleCheck for ElseAfterJumpCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}

/// Reports a call, an index access or a tagged template whose second part starts on a later line
/// than the first ends, which reads as two statements. Only whitespace may stand between the two in
/// the source: Flow type arguments (`f<{\n a: T,\n}>(x)`), which the tree leaves out,
/// keep the call together.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnexpectedMultilineCheck;

const CALL_MESSAGE: &str = "unexpected newline between function and ( of function call";
const BRACKET_MESSAGE: &str = "unexpected newline between object and [ of property access";
const TEMPLATE_MESSAGE: &str = "unexpected newline between template tag and template literal";
const BRACKET_CHILDREN: usize = 4;

/// Whether `token` starts on a later line than `before` ends, with only whitespace between them in
/// `source`, the text as UTF-16 units (a comment between them is a node of its own, so the shape
/// does not match).
fn starts_later(source: &[u16], before: &SyntaxNode, token: &SyntaxNode) -> bool {
    token.span.start_line() > before.span.end_line()
        && source
            .get(before.span.end_offset()..token.span.start_offset())
            .is_none_or(|gap| String::from_utf16_lossy(gap).trim().is_empty())
}

impl UnexpectedMultilineCheck {
    fn collect(source: &[u16], node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind == "singleExpression" {
            matches.extend(Self::check(source, node));
        }
        for child in &node.children {
            Self::collect(source, child, matches);
        }
    }

    fn check(source: &[u16], node: &SyntaxNode) -> Option<RuleMatch> {
        let children = &node.children;
        if children.len() == 2 && children[1].kind == "arguments" {
            let open = children[1].children.first()?;
            starts_later(source, &children[0], open)
                .then(|| RuleMatch::at(open.span, CALL_MESSAGE.to_owned()))
        } else if children.len() == 2 && children[1].kind == "templateStringLiteral" {
            starts_later(source, &children[0], &children[1])
                .then(|| RuleMatch::at(children[1].span, TEMPLATE_MESSAGE.to_owned()))
        } else if children.len() == BRACKET_CHILDREN
            && text(&children[1]) == "["
            && starts_later(source, &children[0], &children[1])
        {
            Some(RuleMatch::at(children[1].span, BRACKET_MESSAGE.to_owned()))
        } else {
            None
        }
    }
}

impl RuleCheck for UnexpectedMultilineCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let source: Vec<u16> = unit.text().encode_utf16().collect();
        let mut matches = Vec::new();
        Self::collect(&source, root, &mut matches);
        matches
    }
}

/// Reports each token of the listed kinds whose text the format finds; `{value}` in the message is
/// the token's text.
#[derive(Debug, Clone)]
pub struct IllegalTokenCheck {
    tokens: BTreeSet<String>,
    format: JavaRegex,
    message: String,
}

impl IllegalTokenCheck {
    /// The check of the tokens of `tokens`.
    #[must_use]
    pub const fn new(tokens: BTreeSet<String>, format: JavaRegex, message: String) -> Self {
        Self {
            tokens,
            format,
            message,
        }
    }

    fn collect(&self, node: &SyntaxNode, found: &mut Vec<RuleMatch>) {
        if node.children.is_empty() {
            found.extend(self.illegal(node));
            return;
        }
        for child in &node.children {
            self.collect(child, found);
        }
    }

    fn illegal(&self, token: &SyntaxNode) -> Option<RuleMatch> {
        let value = leaf_text(token);
        (token.kind != COMMENT_KIND
            && self.tokens.contains(token.kind.as_str())
            && self.format.is_match(value))
            .then(|| RuleMatch::at(token.span, self.message.replace("{value}", value)))
    }
}

impl RuleCheck for IllegalTokenCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        self.collect(root, &mut found);
        found
    }
}

/// Reports the label of a `break` or `continue` that names the innermost loop or `switch`, where
/// the label adds nothing; `{value}` in the message is the label.
#[derive(Debug, Clone)]
pub struct ExtraLabelCheck {
    message: String,
}

/// An enclosing statement a jump may leave: a loop or `switch`, or another labelled statement.
struct LabelFrame {
    breakable: bool,
    label: Option<String>,
}

const BREAKABLE: [&str; 2] = ["iterationStatement", "switchStatement"];

fn label_of(node: &SyntaxNode) -> Option<&SyntaxNode> {
    node.children
        .iter()
        .find(|child| child.kind == "identifier")
}

impl ExtraLabelCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn walk(
        &self,
        node: &SyntaxNode,
        pending: Option<&str>,
        stack: &mut Vec<LabelFrame>,
        matches: &mut Vec<RuleMatch>,
    ) {
        let kind = node.kind.as_str();
        if kind == "labelledStatement" {
            self.labelled(node, stack, matches);
        } else if BREAKABLE.contains(&kind) {
            stack.push(LabelFrame {
                breakable: true,
                label: pending.map(str::to_owned),
            });
            self.children(node, None, stack, matches);
            stack.pop();
        } else if matches!(kind, "breakStatement" | "continueStatement") {
            self.jump(node, stack, matches);
            self.children(node, None, stack, matches);
        } else {
            let passed = if kind == "statement" { pending } else { None };
            self.children(node, passed, stack, matches);
        }
    }

    fn labelled(
        &self,
        node: &SyntaxNode,
        stack: &mut Vec<LabelFrame>,
        matches: &mut Vec<RuleMatch>,
    ) {
        let Some(label) = label_of(node) else {
            self.children(node, None, stack, matches);
            return;
        };
        let name = text(label);
        let breakable_body = node
            .children
            .iter()
            .filter(|child| child.kind == "statement")
            .flat_map(|statement| statement.children.iter())
            .any(|child| BREAKABLE.contains(&child.kind.as_str()));
        if breakable_body {
            self.children(node, Some(&name), stack, matches);
            return;
        }
        stack.push(LabelFrame {
            breakable: false,
            label: Some(name),
        });
        self.children(node, None, stack, matches);
        stack.pop();
    }

    fn jump(&self, node: &SyntaxNode, stack: &[LabelFrame], matches: &mut Vec<RuleMatch>) {
        let Some(label) = label_of(node) else {
            return;
        };
        let name = text(label);
        let Some(frame) = stack
            .iter()
            .rev()
            .find(|frame| frame.breakable || frame.label.as_deref() == Some(&name))
        else {
            return;
        };
        if frame.breakable && frame.label.as_deref() == Some(&name) {
            matches.push(RuleMatch::at(
                label.span,
                self.message.replace("{value}", &name),
            ));
        }
    }

    fn children(
        &self,
        node: &SyntaxNode,
        pending: Option<&str>,
        stack: &mut Vec<LabelFrame>,
        matches: &mut Vec<RuleMatch>,
    ) {
        for child in &node.children {
            self.walk(child, pending, stack, matches);
        }
    }
}

impl RuleCheck for ExtraLabelCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.walk(root, None, &mut Vec::new(), &mut matches);
        matches
    }
}

/// The builtin constructors that check their arguments and throw on a bad one, so a bare
/// `new` of one of them is a validity test and not a discarded object.
const VALIDATING_BUILTINS: [&str; 8] = [
    "URL",
    "URLPattern",
    "Request",
    "Response",
    "Headers",
    "RegExp",
    "Function",
    "TextDecoder",
];

/// Reports an expression statement that only creates an object with `new`, like ESLint `no-new`.
/// A `new` of a builtin that validates its arguments, one in the `try` block of a statement that
/// catches the error, and one of a class or constructor the file declares itself, whose
/// constructor the author wrote to run, are not discarded objects and are left alone.
#[derive(Debug, Clone)]
pub struct UnusedInstantiationCheck {
    message: String,
}

/// The names the file declares itself, as a class or a variable.
fn declared_names(node: &SyntaxNode, names: &mut BTreeSet<String>) {
    let name = match node.kind.as_str() {
        "classDeclaration" => node.children.iter().find(|child| child.kind == "identifier"),
        "variableDeclaration" => node.children.first(),
        _ => None,
    };
    names.extend(name.map(text));
    for child in &node.children {
        declared_names(child, names);
    }
}

impl UnusedInstantiationCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    /// The `new` expression a statement consists of, when it is nothing else.
    fn instantiation(statement: &SyntaxNode) -> Option<&SyntaxNode> {
        let sequence = statement
            .children
            .first()
            .filter(|child| child.kind == "expressionSequence")?;
        let [expression] = sequence.children.as_slice() else {
            return None;
        };
        let parts = &expression.children;
        let new = parts
            .first()
            .is_some_and(|first| first.children.is_empty() && text(first) == "new");
        let called = parts.last().is_some_and(|last| last.kind == "arguments");
        (new && called && parts.len() > 2).then_some(expression)
    }

    /// Whether the constructed type is one whose construction is its own point: a builtin that
    /// throws on a bad argument, or a type the file declares.
    fn constructs_for_effect(expression: &SyntaxNode, declared: &BTreeSet<String>) -> bool {
        let callee = expression.children.get(1).map(text).unwrap_or_default();
        VALIDATING_BUILTINS.contains(&callee.as_str())
            || callee.starts_with("Intl.")
            || declared.contains(&callee)
    }

    fn collect(
        &self,
        node: &SyntaxNode,
        probe: bool,
        declared: &BTreeSet<String>,
        matches: &mut Vec<RuleMatch>,
    ) {
        if node.kind == "expressionStatement"
            && !probe
            && let Some(expression) = Self::instantiation(node)
            && !Self::constructs_for_effect(expression, declared)
        {
            matches.push(RuleMatch::at(node.span, self.message.clone()));
        }
        let mut try_block = node.kind == "tryStatement";
        for child in &node.children {
            let inside = if try_block && child.kind == "block" {
                try_block = false;
                true
            } else {
                probe && child.kind != "functionBody"
            };
            self.collect(child, inside, declared, matches);
        }
    }
}

impl RuleCheck for UnusedInstantiationCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut declared = BTreeSet::new();
        declared_names(root, &mut declared);
        let mut matches = Vec::new();
        self.collect(root, false, &declared, &mut matches);
        matches
    }
}
