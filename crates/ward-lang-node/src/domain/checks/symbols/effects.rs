//! Checks of the callback of `useEffect` and `useLayoutEffect` imported from React (or called as a
//! member of the React import): an `async` callback, and a callback that registers something and
//! returns no cleanup.
//!
//! An effect counts as cleaning up when the callback returns a value on any path (`return () => ...`,
//! `return unsubscribe`, `return store.subscribe(...)`); a cleanup on only some paths is accepted, as
//! the check cannot prove the other paths leak.

use super::react::{argument_expressions, body_roots, call_parts, constructed, function_core, member_of, walk_shallow};
use super::stability::{hook_named, react_imports};
use super::tree::{dotted_name, function_of};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, first_leaf, text};
use ward_analysis_engine::domain::rule::RuleMatch;

const EFFECTS: [&str; 2] = ["useEffect", "useLayoutEffect"];
const TIMERS: [&str; 2] = ["setInterval", "setTimeout"];
const REGISTRATIONS: [&str; 5] = ["addEventListener", "setInterval", "setTimeout", "subscribe", "observe"];

/// The callbacks of the effects of a file, with the span of the effect call.
fn effect_callbacks(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let imports = react_imports(root);
    if imports.named.is_empty() && imports.namespaces.is_empty() {
        return Vec::new();
    }
    ward_analysis_engine::domain::check::visits(root, &|kind| kind == "singleExpression")
        .into_iter()
        .filter_map(|visit| {
            let (callee, arguments) = call_parts(visit.node)?;
            let hook = hook_named(&dotted_name(callee)?, &imports).map(str::to_owned)?;
            let first = argument_expressions(arguments).into_iter().next()?;
            EFFECTS.contains(&hook.as_str()).then(|| function_of(first)).flatten()
        })
        .collect()
}

fn is_async(callback: &SyntaxNode) -> bool {
    function_core(callback).children.iter().any(|child| child.kind == "'async'")
}

/// Reports an `async` function passed as the callback of an effect, at the callback.
#[derive(Debug, Clone)]
pub struct AsyncEffectCheck(pub String);

impl RuleCheck for AsyncEffectCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        effect_callbacks(root).into_iter().filter(|callback| is_async(callback)).map(|callback| RuleMatch::at(callback.span, self.0.clone())).collect()
    }
}

/// Reports an effect that registers a listener, timer, subscription or observer and returns no
/// cleanup, at the registration. The message carries `{value}`, the registering call.
#[derive(Debug, Clone)]
pub struct EffectCleanupCheck(pub String);

impl RuleCheck for EffectCleanupCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        effect_callbacks(root)
            .into_iter()
            .filter(|callback| !is_async(callback))
            .map(function_core)
            .filter_map(unreleased)
            .map(|(span, name)| RuleMatch::at(span, self.0.replace("{value}", &name)))
            .collect()
    }
}

/// The first registration of the function when nothing it returns can release it.
fn unreleased(function: &SyntaxNode) -> Option<(Span, String)> {
    let roots = body_roots(function);
    if function.children.iter().any(|child| child.kind == "arrowFunctionBody" && !child.children.iter().any(|c| c.kind == "functionBody")) {
        return roots.first().and_then(|expression| registration(expression, &[])).filter(|(_, name)| name != "subscribe");
    }
    let locals = local_constructions(&roots);
    let mut first = None;
    let mut returns = false;
    walk_shallow(&roots, &mut |node, _| {
        returns |= node.kind == "returnStatement" && node.children.iter().any(|child| child.kind == "expressionSequence");
        if first.is_none() {
            first = registration(node, &locals);
        }
    });
    first.filter(|_| !returns)
}

/// The names declared in the roots with a `new` expression: `const observer = new ResizeObserver(...)`.
fn local_constructions(roots: &[&SyntaxNode]) -> Vec<(String, String)> {
    let mut found = Vec::new();
    walk_shallow(roots, &mut |node, _| {
        if node.kind != "variableDeclaration" {
            return;
        }
        let Some(equals) = node.children.iter().position(|child| child.kind == "'='") else { return };
        let (Some(name), Some(init)) = (node.children.first(), node.children.get(equals + 1)) else { return };
        if let Some(class) = constructed(init) {
            found.push((text(name), class));
        }
    });
    found
}

/// The registration a node is, when it is a call that adds something that outlives the effect: the
/// span of the call and what it calls. `addEventListener` on an object the effect creates itself is
/// not one, as the listener goes away with the object.
fn registration(node: &SyntaxNode, locals: &[(String, String)]) -> Option<(Span, String)> {
    let (callee, _) = call_parts(node)?;
    let span = first_leaf(callee)?.span;
    if let Some(name) = dotted_name(callee).filter(|name| !name.contains('.')) {
        return TIMERS.contains(&name.as_str()).then_some((span, name));
    }
    let (object, member) = member_of(callee)?;
    if !REGISTRATIONS.contains(&member.as_str()) {
        return None;
    }
    let owner = text(object);
    let created = locals.iter().find(|(name, _)| *name == owner).map(|(_, class)| class.as_str());
    let accepted = match member.as_str() {
        "observe" => created.is_some_and(|class| class.ends_with("Observer")) || constructed(object).is_some_and(|class| class.ends_with("Observer")),
        "addEventListener" => created.is_none() && constructed(object).is_none(),
        _ => true,
    };
    accepted.then_some((span, member))
}
