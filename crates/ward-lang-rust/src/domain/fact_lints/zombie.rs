//! The children that `zombie-processes` cannot express as a shape (#1329): one that is spawned and dropped on the spot,
//! one spawned on a command held in a variable, and one moved or spawned into a struct that nothing waits on. Whether
//! a struct has a `Drop`, and the type of a command, come from the compiler's facts; whatever may still be waited on
//! is left alone.
use super::shapes::{MethodCall, call, every, method_call, unwrapped};
use crate::domain::trees::{child, find, leaves, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::types::{FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::{FactNeed, RuleMatch};

/// The note on an expression that builds a struct without a `Drop`.
pub const PLAIN_STRUCT: &str = "struct-without-drop";
/// The note on an expression that builds a struct with a `Drop`.
pub const DROPPING_STRUCT: &str = "struct-with-drop";
/// The name of the standard library's `Command`, as the facts spell a type of the standard library.
const COMMAND: &str = "Command";
/// The methods that pass the child of a `spawn` on, so that dropping their result drops the child.
const PASSING: [&str; 6] = ["unwrap", "expect", "ok", "map_err", "context", "with_context"];
/// The methods that collect the exit status of a child.
const WAITS: [&str; 3] = ["wait", "try_wait", "wait_with_output"];

struct Zombies {
    inner: Box<dyn RuleCheck>,
    message: String,
}

/// The shape check `inner`, with the children that are dropped where they are spawned or held by a struct that
/// nothing waits on.
#[must_use]
pub fn zombie_processes(inner: Box<dyn RuleCheck>, message: String) -> Box<dyn RuleCheck> {
    Box::new(Zombies { inner, message })
}

/// What one function body is read with: its statements and the facts of its file.
struct Body<'a> {
    node: &'a SyntaxNode,
    types: &'a UnitTypeFacts,
}

impl Zombies {
    fn kept(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let bodies: Vec<Body<'_>> = every(root, "function_").into_iter().filter_map(|f| child(f, "blockExpression")).map(|node| Body { node, types }).collect();
        let mut found = self.inner.matches(root, unit);
        found.retain(|found| found.span.as_ref().is_some_and(|span| !gathered(root, span) && binds_child(&bodies, span)));
        let mut spans = Vec::new();
        bodies.iter().for_each(|body| body.forgotten(body.node, &mut spans));
        found.extend(spans.into_iter().map(|span| RuleMatch::at(span, self.message.clone()).with_certainty(Certainty::Low)));
        found
    }
}

impl RuleCheck for Zombies {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn needs(&self) -> FactNeed {
        FactNeed::of(&["expression"], &[FactKind::Type])
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        self.kept(root, unit, &UnitTypeFacts::default())
    }

    fn matches_typed(&self, root: &SyntaxNode, unit: &SourceUnit, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        self.kept(root, unit, types)
    }
}

/// Whether the statement at `span`, which names a child, spawns a process and does not put it straight
/// into a struct, which `forgotten` decides.
fn binds_child(bodies: &[Body<'_>], span: &Span) -> bool {
    let within = |body: &&Body<'_>| body.node.span.start_offset() <= span.start_offset() && span.end_offset() <= body.node.span.end_offset();
    let Some(body) = bodies.iter().rfind(within) else { return false };
    let statement = every(body.node, "letStatement").into_iter().find(|l| l.span.start_offset() == span.start_offset());
    let Some(statement) = statement else { return false };
    let value = child(statement, "expression");
    !value.is_some_and(|v| body.builds_struct(v)) && (spellings(statement, COMMAND, 0) > 0 || body.spawns_on_held_command(statement))
}

/// Whether the child that the statement at `span` binds is put by value into an array, a tuple or the input of a
/// macro, which may hand it on.
fn gathered(root: &SyntaxNode, span: &Span) -> bool {
    let binding = every(root, "letStatement").into_iter().find(|l| l.span.start_offset() == span.start_offset());
    let spelled = binding.and_then(|l| child(l, "patternNoTopAlt")).and_then(|p| find(p, "identifierPattern")).and_then(|p| child(p, "identifier"));
    let Some(spelled) = spelled.map(name) else { return false };
    let holders = ["arrayExpression", "tupleExpression", "macroInvocation", "macroInvocationSemi"];
    holders.iter().flat_map(|kind| every(root, kind)).filter(|h| h.span.start_offset() > span.start_offset()).any(|h| taken_whole(h, &spelled))
}

/// Whether `spelled` is written below `node` other than as the receiver of a method or a field.
fn taken_whole(node: &SyntaxNode, spelled: &str) -> bool {
    let mut all = Vec::new();
    leaves(node, &mut all);
    all.iter().enumerate().any(|(at, leaf)| leaf.kind.ends_with("IDENTIFIER") && text(leaf) == spelled && all.get(at + 1).is_none_or(|next| text(next) != "."))
}

impl Body<'_> {
    /// The statements below `node`, in this function, that forget a child.
    fn forgotten(&self, node: &SyntaxNode, found: &mut Vec<Span>) {
        let forgets = match node.kind.as_str() {
            "function_" => return,
            "expressionStatement" => child(node, "expression").is_some_and(|v| self.drops_child(v)),
            "expression" => discarded(node).is_some_and(|v| self.drops_child(v)),
            "letStatement" => self.let_forgets(node),
            _ => false,
        };
        if forgets {
            found.push(node.span);
        }
        node.children.iter().for_each(|c| self.forgotten(c, found));
    }

    /// Whether dropping `value` drops a child it has just spawned, alone or in a struct.
    fn drops_child(&self, value: &SyntaxNode) -> bool {
        self.spawns(value) || !self.held_in(value, &|v| self.spawns(v)).is_empty()
    }

    fn let_forgets(&self, statement: &SyntaxNode) -> bool {
        let Some(value) = child(statement, "expression") else { return false };
        let Some(pattern) = child(statement, "patternNoTopAlt") else { return false };
        let binding = find(pattern, "identifierPattern").and_then(|p| child(p, "identifier")).map(name);
        let held = self.held_in(value, &|v| self.spawns(v));
        if !held.is_empty() {
            return self.holder_forgotten(pattern, &held, statement);
        }
        if !self.spawns(value) {
            return false;
        }
        text(pattern) == "_" || binding.is_some_and(|binding| self.held_and_forgotten(&binding, statement.span.end_offset()))
    }

    /// Whether `value` is a child straight from `spawn()` on a command that nothing kills when it is dropped.
    fn spawns(&self, value: &SyntaxNode) -> bool {
        let value = unwrapped(value);
        if let [inner, question] = value.children.as_slice()
            && question.kind == "'?'"
        {
            return self.spawns(inner);
        }
        match method_call(value) {
            Some(method) if PASSING.contains(&method.name.as_str()) => self.spawns(method.receiver),
            Some(method) => method.name == "spawn" && method.arguments.is_empty() && (new_command(method.receiver) || self.held_command(method.receiver)),
            None => false,
        }
    }

    /// Whether `statement` calls `spawn` on a command held in a variable.
    fn spawns_on_held_command(&self, statement: &SyntaxNode) -> bool {
        let calls = every(statement, "expression").into_iter().filter_map(method_call);
        calls.into_iter().any(|m| m.name == "spawn" && m.arguments.is_empty() && self.held_command(m.receiver))
    }

    /// Whether the builder chain `value` starts at a variable that is a command: the facts say it is the standard
    /// library's, or, where they do not know its type, this function makes it with `Command::new`, only calls
    /// methods on it and never asks to kill the child on drop.
    fn held_command(&self, value: &SyntaxNode) -> bool {
        let mut value = unwrapped(value);
        while let Some(method) = method_call(value) {
            if kills_on_drop(&method) {
                return false;
            }
            value = unwrapped(method.receiver);
        }
        match &self.types.at(&value.span).ty {
            Some(ty) => is_command(ty),
            None => self.made_here(&text(value)),
        }
    }

    fn made_here(&self, spelled: &str) -> bool {
        let made = every(self.node, "letStatement").into_iter().find(|statement| {
            let bound = find(statement, "identifierPattern").and_then(|p| child(p, "identifier"));
            bound.is_some_and(|b| name(b) == spelled) && child(statement, "expression").is_some_and(new_command)
        });
        let Some(made) = made else { return false };
        let written = written(self.node, made.span.end_offset());
        let mut uses = written.iter().enumerate().filter(|(_, leaf)| *leaf == spelled);
        uses.all(|(at, _)| match &written[at + 1..] {
            // `v.kill_on_drop(true)`: the argument is the second token after the name.
            [dot, method, rest @ ..] => dot == "." && (method != "kill_on_drop" || rest.get(1).is_some_and(|argument| argument == "false")),
            _ => false,
        })
    }
}

/// The structs that hold a child.
impl Body<'_> {
    /// Whether `value` builds a struct, as its syntax or the facts say.
    fn builds_struct(&self, value: &SyntaxNode) -> bool {
        let value = unwrapped(value);
        let value = match value.children.as_slice() {
            [inner, question] if question.kind == "'?'" => unwrapped(inner),
            _ => value,
        };
        let noted = &self.types.at(&value.span).annotations;
        child(value, "structExpression").is_some() || noted.iter().any(|n| n == PLAIN_STRUCT || n == DROPPING_STRUCT)
    }

    /// The fields of the struct that `value` builds which take a child, when the struct has no `Drop`.
    fn held_in(&self, value: &SyntaxNode, is_child: &dyn Fn(&SyntaxNode) -> bool) -> Vec<String> {
        let value = unwrapped(value);
        if !self.types.at(&value.span).annotations.iter().any(|note| note == PLAIN_STRUCT) {
            return Vec::new();
        }
        if let Some(literal) = child(value, "structExpression").and_then(|s| child(s, "structExprStruct")) {
            let fields = every(literal, "structExprField").into_iter();
            let taken = fields.filter(|field| is_child(child(field, "expression").unwrap_or(field)));
            return taken.map(|field| child(field, "identifier").map_or_else(|| text(field), name)).collect();
        }
        let arguments = call(value).map(|c| c.arguments).unwrap_or_default();
        arguments.iter().enumerate().filter(|(_, argument)| is_child(argument)).map(|(at, _)| at.to_string()).collect()
    }

    /// Whether the holder that `statement` binds to `pattern` is dropped with the children of its `fields`: it is
    /// `_`, or every later use only reads a field, and calls on a child nothing that waits for it.
    fn holder_forgotten(&self, pattern: &SyntaxNode, fields: &[String], statement: &SyntaxNode) -> bool {
        if text(pattern) == "_" {
            return true;
        }
        let Some(holder) = find(pattern, "identifierPattern").and_then(|p| child(p, "identifier")).map(name) else { return false };
        let written = written(self.node, statement.span.end_offset());
        let mut uses = written.iter().enumerate().filter(|(_, leaf)| **leaf == holder);
        uses.all(|(at, _)| match &written[at + 1..] {
            [dot, member, rest @ ..] => dot == "." && only_reads(fields, member, rest),
            _ => false,
        })
    }

    /// Whether the child bound to `spelled` goes, after `from`, only into structs that are dropped with it: every
    /// other use of the name reads a field or calls a method that does not wait.
    fn held_and_forgotten(&self, spelled: &str, from: usize) -> bool {
        let (mut moved, mut read) = (0, 0);
        let takes = |value: &SyntaxNode| text(value) == spelled;
        for statement in every(self.node, "letStatement").into_iter().filter(|l| l.span.start_offset() >= from) {
            let Some(pattern) = child(statement, "patternNoTopAlt") else { continue };
            let held = child(statement, "expression").map_or_else(Vec::new, |v| self.held_in(v, &takes));
            moved += if held.is_empty() || !self.holder_forgotten(pattern, &held, statement) { 0 } else { held.len() };
        }
        for statement in every(self.node, "expressionStatement").into_iter().filter(|s| s.span.start_offset() >= from) {
            moved += child(statement, "expression").map_or(0, |v| self.held_in(v, &takes).len());
        }
        for expression in every(self.node, "expression").into_iter().filter(|e| e.span.start_offset() >= from) {
            moved += discarded(expression).map_or(0, |v| self.held_in(v, &takes).len());
            read += usize::from(reads(expression, spelled));
        }
        moved > 0 && moved + read == variables(self.node, spelled, from)
    }
}

/// Whether `holder.member`, followed by `rest`, reads the holder without waiting for the child of one of its
/// `fields`: no method of the holder, and on a child only a method that does not wait.
fn only_reads(fields: &[String], member: &str, rest: &[String]) -> bool {
    match rest {
        [open, ..] if open == "(" => false,
        _ if !fields.iter().any(|field| field == member) => true,
        [dot, method, ..] => dot == "." && !WAITS.contains(&method.as_str()),
        _ => false,
    }
}

/// The value that `_ = value` throws away.
fn discarded(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let [target, equals, value] = node.children.as_slice() else { return None };
    (equals.kind == "'='" && text(target) == "_").then_some(value)
}

/// Whether the type is the standard library's `Command`, or a reference to it.
fn is_command(ty: &TypeRef) -> bool {
    ty.name == COMMAND || ty.name.starts_with('&') && ty.arguments.first().is_some_and(is_command)
}

/// How often the tokens below `node` from `from` on spell `spelled` as a variable: not as a field after a `.`.
fn variables(node: &SyntaxNode, spelled: &str, from: usize) -> usize {
    let written = written(node, from);
    written.iter().enumerate().filter(|(at, leaf)| *leaf == spelled && at.checked_sub(1).is_none_or(|before| written[before] != ".")).count()
}

/// The tokens below `node` from `from` on.
fn written(node: &SyntaxNode, from: usize) -> Vec<String> {
    let mut all = Vec::new();
    leaves(node, &mut all);
    all.iter().filter(|leaf| leaf.span.start_offset() >= from).map(|leaf| text(leaf)).collect()
}

/// Whether the builder chain `value` starts at `Command::new` and does not ask to kill the child on drop.
fn new_command(value: &SyntaxNode) -> bool {
    let value = unwrapped(value);
    match method_call(value) {
        Some(method) => !kills_on_drop(&method) && new_command(method.receiver),
        None => call(value).is_some_and(|c| text(c.callee).ends_with("Command::new")),
    }
}

fn kills_on_drop(method: &MethodCall<'_>) -> bool {
    method.name == "kill_on_drop" && method.arguments.first().is_none_or(|a| text(a) != "false")
}

/// Whether `expression` reads a field of `spelled` or calls a method on it that does not wait.
fn reads(expression: &SyntaxNode, spelled: &str) -> bool {
    let [receiver, dot, member, ..] = expression.children.as_slice() else { return false };
    dot.kind == "'.'" && text(receiver) == spelled && !WAITS.contains(&text(member).as_str())
}

/// How many identifiers below `node` from `from` on spell `spelled`.
fn spellings(node: &SyntaxNode, spelled: &str, from: usize) -> usize {
    let mut all = Vec::new();
    leaves(node, &mut all);
    all.iter().filter(|l| l.span.start_offset() >= from && l.kind.ends_with("IDENTIFIER") && text(l) == spelled).count()
}
