//! The children that `zombie-processes` cannot express as a shape (#1329): one that is spawned and dropped on the spot,
//! and one moved into a struct of the file that nothing can wait on. Whatever may still be waited on is left alone.
use super::shapes::{MethodCall, call, every, method_call, unwrapped};
use crate::domain::trees::{child, children, find, leaves, name, text};
use ward_analysis_api::domain::ir::{Certainty, SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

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

impl RuleCheck for Zombies {
    fn node_kinds(&self) -> std::collections::BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = self.inner.matches(root, unit);
        found.retain(|found| !found.span.as_ref().is_some_and(|span| gathered(root, span)));
        let mut spans = Vec::new();
        for body in every(root, "function_").into_iter().filter_map(|f| child(f, "blockExpression")) {
            forgotten(root, body, body, &mut spans);
        }
        found.extend(spans.into_iter().map(|span| RuleMatch::at(span, self.message.clone()).with_certainty(Certainty::Low)));
        found
    }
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

/// The statements below `node`, in the body of one function, that forget a child.
fn forgotten(root: &SyntaxNode, body: &SyntaxNode, node: &SyntaxNode, found: &mut Vec<Span>) {
    let forgets = match node.kind.as_str() {
        "function_" => return,
        "expressionStatement" => child(node, "expression").is_some_and(spawns),
        "letStatement" => let_forgets(root, body, node),
        _ => false,
    };
    if forgets {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| forgotten(root, body, c, found));
}

fn let_forgets(root: &SyntaxNode, body: &SyntaxNode, statement: &SyntaxNode) -> bool {
    if !child(statement, "expression").is_some_and(spawns) {
        return false;
    }
    let Some(pattern) = child(statement, "patternNoTopAlt") else { return false };
    if text(pattern) == "_" {
        return true;
    }
    let Some(binding) = find(pattern, "identifierPattern").and_then(|p| child(p, "identifier")) else { return false };
    held_and_forgotten(root, body, &name(binding), statement.span.end_offset())
}

/// Whether `value` is a child straight from `Command::new(..)..spawn()` that nothing kills when it is dropped.
fn spawns(value: &SyntaxNode) -> bool {
    let value = unwrapped(value);
    if let [inner, question] = value.children.as_slice()
        && question.kind == "'?'"
    {
        return spawns(inner);
    }
    match method_call(value) {
        Some(method) if PASSING.contains(&method.name.as_str()) => spawns(method.receiver),
        Some(method) => method.name == "spawn" && method.arguments.is_empty() && new_command(method.receiver),
        None => false,
    }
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

/// Whether the child bound to `spelled` goes, after `from`, only into structs that are dropped with it: every other
/// use of the name reads a field or calls a method that does not wait.
fn held_and_forgotten(root: &SyntaxNode, body: &SyntaxNode, spelled: &str, from: usize) -> bool {
    let (mut moved, mut read) = (0, 0);
    for holder in every(body, "letStatement").into_iter().filter(|l| l.span.start_offset() >= from) {
        moved += moves_into_forgotten_holder(root, body, holder, spelled);
    }
    for statement in every(body, "expressionStatement").into_iter().filter(|s| s.span.start_offset() >= from) {
        moved += child(statement, "expression").map_or(0, |value| moves(root, value, spelled));
    }
    for expression in every(body, "expression").into_iter().filter(|e| e.span.start_offset() >= from) {
        read += usize::from(reads(expression, spelled));
    }
    moved > 0 && moved + read == spellings(body, spelled, from)
}

/// How many times `let holder = Struct { child }` moves `spelled` into a holder that is never named again.
fn moves_into_forgotten_holder(root: &SyntaxNode, body: &SyntaxNode, statement: &SyntaxNode, spelled: &str) -> usize {
    let holder = child(statement, "patternNoTopAlt").and_then(|p| if text(p) == "_" { Some(None) } else { find(p, "identifierPattern").and_then(|i| child(i, "identifier")).map(|i| Some(name(i))) });
    let unnamed = holder.is_some_and(|holder| holder.is_none_or(|holder| spellings(body, &holder, 0) == 1));
    child(statement, "expression").filter(|_| unnamed).map_or(0, |value| moves(root, value, spelled))
}

/// How many times the struct that `value` builds takes `spelled` by value, when the struct is one of the file that no
/// code can give a `Drop`.
fn moves(root: &SyntaxNode, value: &SyntaxNode, spelled: &str) -> usize {
    let value = unwrapped(value);
    let literal = child(value, "structExpression").and_then(|s| child(s, "structExprStruct"));
    if let Some(literal) = literal {
        let fields = every(literal, "structExprField").into_iter();
        let taken = fields.filter(|field| child(field, "expression").map_or_else(|| text(field) == spelled, |v| text(v) == spelled)).count();
        return if child(literal, "pathInExpression").is_some_and(|path| never_dropped(root, &text(path))) { taken } else { 0 };
    }
    let tuple = call(value).filter(|c| never_dropped(root, &text(c.callee)));
    tuple.map_or(0, |c| c.arguments.iter().filter(|a| text(a) == spelled).count())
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

/// Whether `written` names a private struct of a file that loads no module, with no `Drop` here and no macro that
/// names it: nothing else can give it one.
fn never_dropped(root: &SyntaxNode, written: &str) -> bool {
    let private = every(root, "visItem").into_iter().any(|item| {
        let declared = child(item, "struct_").and_then(|s| find(s, "identifier")).is_some_and(|i| name(i) == written);
        declared && child(item, "visibility").is_none()
    });
    let loads = every(root, "module").into_iter().any(|m| child(m, "';'").is_some());
    let dropped = every(root, "traitImpl").into_iter().any(|i| {
        let for_it = child(i, "type_").is_some_and(|ty| text(ty).split('<').next() == Some(written));
        for_it && children(i, "typePath").any(|path| text(path).ends_with("Drop"))
    });
    let in_macro = every(root, "macroInvocation").into_iter().chain(every(root, "macroInvocationSemi")).any(|m| spellings(m, written, 0) > 0);
    private && !loads && !dropped && !in_macro
}
