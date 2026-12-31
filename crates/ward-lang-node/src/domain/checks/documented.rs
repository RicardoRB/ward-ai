//! Forms that a rule's definition excepts and a shape cannot say: the findings of another check,
//! without those at such a form.

use super::eslint::returns::{has_void, is_promise_of_void};
use super::union_types::union_members;
use crate::domain::syntax::{leaf_text, leaves};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, text, visits};
use ward_analysis_engine::domain::views::UnitViews;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The members that a window or a worker has and no other global object.
const WINDOW_MEMBERS: [&str; 44] = [
    "innerWidth", "innerHeight", "outerWidth", "outerHeight", "scrollX", "scrollY", "pageXOffset",
    "pageYOffset", "screenX", "screenY", "screenLeft", "screenTop", "devicePixelRatio",
    "visualViewport", "screen", "history", "frames", "frameElement", "parent", "top", "opener",
    "closed", "postMessage", "focus", "blur", "open", "print", "stop", "moveTo", "moveBy",
    "resizeTo", "resizeBy", "scroll", "scrollTo", "scrollBy", "getSelection", "find", "matchMedia",
    "getComputedStyle", "importScripts", "skipWaiting", "clients", "registration", "onmessage",
];
/// The events that only a window fires.
const WINDOW_EVENTS: [&str; 11] = [
    "resize", "scroll", "load", "unload", "beforeunload", "hashchange", "popstate", "pageshow",
    "pagehide", "storage", "message",
];

/// Which forms the findings are not reported at.
#[derive(Debug, Clone, Copy)]
pub enum Documented {
    /// An import or re-export of types only, which no program reads when it runs.
    TypeOnlyModule,
    /// A `return` in a function whose return type is written and is not `void` or `undefined`.
    TypedReturn,
    /// A read of a member or an event that only a window or a worker has.
    WindowMember,
    /// The declaration list in the head of a `for`, whose names belong to the loop.
    LoopHead,
    /// A member marked `override`, whose name the class it extends chose; its body is not excepted.
    Override,
    /// An exported interface, which another file may add members to by module augmentation.
    ExportedInterface,
}

/// The findings of another check, without those at a documented form.
#[derive(Debug, Clone)]
pub struct DocumentedCheck<C> {
    inner: C,
    form: Documented,
}

impl<C> DocumentedCheck<C> {
    /// The check over the findings of `inner`.
    #[must_use]
    pub const fn new(inner: C, form: Documented) -> Self {
        Self { inner, form }
    }
}

impl<C> DocumentedCheck<C> {
    fn without_forms(&self, root: &SyntaxNode, mut found: Vec<RuleMatch>) -> Vec<RuleMatch> {
        let mut spans = Vec::new();
        match self.form {
            Documented::TypeOnlyModule => type_only_modules(root, &mut spans),
            Documented::TypedReturn => typed_returns(root, false, &Aliases::of(root), &mut spans),
            Documented::WindowMember => window_members(root, &mut spans),
            Documented::LoopHead => loop_heads(root, &mut spans),
            Documented::Override => overrides(root, &mut spans),
            Documented::ExportedInterface => exported_interfaces(root, &mut spans),
        }
        // a member, its name or a `return` is excepted as written, not what stands inside it
        let inside = !matches!(self.form, Documented::Override | Documented::TypedReturn | Documented::ExportedInterface);
        found.retain(|matched| {
            matched.span.is_none_or(|span| {
                let found = (span.start_offset(), span.end_offset());
                !spans.iter().any(|&(start, end)| {
                    if inside { start <= found.0 && found.1 <= end } else { (start, end) == found }
                })
            })
        });
        found
    }
}

impl<C: RuleCheck> RuleCheck for DocumentedCheck<C> {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        self.without_forms(root, self.inner.matches(root, unit))
    }

    fn matches_viewed(&self, root: &SyntaxNode, unit: &SourceUnit, views: &UnitViews) -> Vec<RuleMatch> {
        self.without_forms(root, self.inner.matches_viewed(root, unit, views))
    }
}

type Spans = Vec<(usize, usize)>;

fn span_of(node: &SyntaxNode) -> (usize, usize) {
    (node.span.start_offset(), node.span.end_offset())
}

fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|child| child.kind == kind)
}

fn type_only_modules(node: &SyntaxNode, spans: &mut Spans) {
    if matches!(node.kind.as_str(), "importStatement" | "exportStatement") && only_types(node) {
        spans.push(span_of(node));
        return;
    }
    node.children.iter().for_each(|child| type_only_modules(child, spans));
}

/// Whether a statement is marked `type`, or each name it lists is.
fn only_types(statement: &SyntaxNode) -> bool {
    if child(statement, "typeOnlyModifier").is_some() {
        return true;
    }
    let Some(block) = child(statement, "importFromBlock").or_else(|| child(statement, "exportFromBlock"))
    else {
        return false;
    };
    if child(block, "typeOnlyModifier").is_some() {
        return true;
    }
    // a default or namespace import beside the names loads the module
    if child(block, "importDefault").is_some() || child(block, "importNamespace").is_some() {
        return false;
    }
    child(block, "importModuleItems")
        .or_else(|| child(block, "exportModuleItems"))
        .is_some_and(|items| {
            let mut names = items.children.iter().filter(|item| item.kind.ends_with("AliasName")).peekable();
            names.peek().is_some() && names.all(|name| child(name, "typeOnlyModifier").is_some())
        })
}

/// The `return` statements of the functions whose written return type needs a value; `typed` says
/// whether the function around `node` is one.
fn typed_returns(node: &SyntaxNode, typed: bool, aliases: &Aliases<'_>, spans: &mut Spans) {
    let function = node.kind != "arrowFunctionBody"
        && (child(node, "functionBody").is_some() || child(node, "arrowFunctionBody").is_some());
    let typed = if function { needs_value(node, aliases) } else { typed };
    if typed && node.kind == "returnStatement" {
        spans.push(span_of(node));
    }
    node.children.iter().for_each(|child| typed_returns(child, typed, aliases, spans));
}

/// The types that the plain type aliases of a file stand for, by name: those it declares once,
/// without type parameters, under a name that no type parameter takes.
struct Aliases<'t>(BTreeMap<String, &'t SyntaxNode>);

impl<'t> Aliases<'t> {
    fn of(root: &'t SyntaxNode) -> Self {
        let mut declared: BTreeMap<String, Vec<Option<&SyntaxNode>>> = BTreeMap::new();
        for visit in visits(root, &|kind| kind == "typeAliasDeclaration" || kind == "typeParameter") {
            let Some(name) = visit.node.children.iter().find(|part| part.kind == "identifier") else {
                continue;
            };
            let plain = visit.node.kind == "typeAliasDeclaration" && child(visit.node, "typeParameters").is_none();
            declared.entry(text(name)).or_default().push(child(visit.node, "type_").filter(|_| plain));
        }
        Self(declared.into_iter().filter_map(|(name, found)| match found.as_slice() {
            [Some(ty)] => Some((name, *ty)),
            _ => None,
        })
        .collect())
    }

    /// The members of the union `ty`, each alias of the file opened once.
    fn members<'a>(&'a self, ty: &'a SyntaxNode, seen: &mut BTreeSet<String>, found: &mut Vec<&'a SyntaxNode>) {
        for member in union_members(ty) {
            // a type that is only a name is its identifier
            let name = (member.kind == "Identifier").then(|| text(member));
            match name.filter(|name| self.0.contains_key(name) && seen.insert(name.clone())) {
                Some(name) => self.members(self.0[&name], seen, found),
                None => found.push(member),
            }
        }
    }
}

fn needs_value(function: &SyntaxNode, aliases: &Aliases<'_>) -> bool {
    // an arrow or a method holds its return type in its parameters or its signature
    child(function, "typeAnnotation")
        .or_else(|| {
            ["callSignature", "arrowFunctionParameters"]
                .iter()
                .filter_map(|holder| child(function, holder))
                .find_map(|holder| child(holder, "typeAnnotation"))
        })
        .is_some_and(|annotation| {
            // a type predicate that asserts is left by a bare return
            if text(annotation).trim_start_matches([':', ' ']).starts_with("asserts") {
                return false;
            }
            child(annotation, "type_").is_none_or(|ty| {
                let valueless = |member: &SyntaxNode| matches!(text(member).as_str(), "undefined" | "never" | "any" | "unknown");
                let mut members = Vec::new();
                aliases.members(ty, &mut BTreeSet::new(), &mut members);
                !(members.iter().copied().any(has_void)
                    || members.iter().copied().any(is_promise_of_void)
                    || members.iter().copied().all(valueless))
            })
        })
}

fn window_members(node: &SyntaxNode, spans: &mut Spans) {
    if let Some(object) = window_member(node).or_else(|| window_event(node)) {
        spans.push(span_of(object));
    }
    node.children.iter().for_each(|child| window_members(child, spans));
}

fn loop_heads(node: &SyntaxNode, spans: &mut Spans) {
    if node.kind == "iterationStatement"
        && let Some(list) = child(node, "variableDeclarationList")
    {
        spans.push(span_of(list));
    }
    node.children.iter().for_each(|child| loop_heads(child, spans));
}

/// The interfaces that the file exports: declared with `export`, or declared at the top of the file
/// and named by an export of its own.
fn exported_interfaces(root: &SyntaxNode, spans: &mut Spans) {
    declared_exported(root, spans);
    let mut names = BTreeSet::new();
    exported_names(root, &mut names);
    let elements = child(root, "sourceElements").into_iter().flat_map(|elements| &elements.children);
    let top = elements.filter_map(|element| child(element, "statement").and_then(|statement| child(statement, "interfaceDeclaration")));
    spans.extend(
        top.filter(|interface| child(interface, "identifier").is_some_and(|name| names.contains(&written(name))))
            .map(span_of),
    );
}

fn declared_exported(node: &SyntaxNode, spans: &mut Spans) {
    if child(node, "'export'").is_some() {
        let statement = child(node, "statement").unwrap_or(node);
        let holder = child(statement, "exportStatement").unwrap_or(statement);
        spans.extend(child(holder, "interfaceDeclaration").map(span_of));
    }
    node.children.iter().for_each(|child| declared_exported(child, spans));
}

fn written(node: &SyntaxNode) -> String {
    leaves(node).into_iter().map(leaf_text).collect()
}

/// The local names of `export { X }`, `export { X as Y }`, `export default X` and `export = X`.
fn exported_names(node: &SyntaxNode, names: &mut BTreeSet<String>) {
    if node.kind == "exportStatement" {
        let words: Vec<&str> = leaves(node).into_iter().map(leaf_text).collect();
        if let Some(block) = child(node, "exportFromBlock") {
            // `export { X } from './other'` names what the other module declares
            if !leaves(block).into_iter().any(|leaf| leaf_text(leaf) == "from") {
                let items = child(block, "exportModuleItems").into_iter().flat_map(|items| &items.children);
                names.extend(items.filter_map(|item| child(item, "moduleExportName").map(written)));
            }
        } else if let [_, keyword, name, ..] = words.as_slice()
            && matches!(*keyword, "default" | "=")
        {
            names.insert((*name).to_owned());
        }
        return;
    }
    node.children.iter().for_each(|child| exported_names(child, names));
}

fn overrides(node: &SyntaxNode, spans: &mut Spans) {
    if node.kind == "propertyMemberDeclaration"
        && marked_override(node)
        && let Some(name) = member_name(node)
    {
        spans.extend([span_of(node), span_of(name)]);
    }
    node.children.iter().for_each(|child| overrides(child, spans));
}

/// The first name written in a member, which is the member's own.
fn member_name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if matches!(node.kind.as_str(), "propertyName" | "classElementName") {
        return Some(node);
    }
    node.children
        .iter()
        .filter(|child| !matches!(child.kind.as_str(), "decoratorList" | "functionBody"))
        .find_map(member_name)
}

/// Whether the modifiers of a member, outside its body, hold `override`.
fn marked_override(node: &SyntaxNode) -> bool {
    node.kind == "'override'"
        || (node.kind != "functionBody" && node.children.iter().any(marked_override))
}

/// The object and the name of `window.name` and `self.name`.
fn member_of_window(node: &SyntaxNode) -> Option<(&SyntaxNode, String)> {
    let [object, dot, name] = node.children.as_slice() else {
        return None;
    };
    (node.kind == "singleExpression"
        && dot.kind == "'.'"
        && matches!(text(object).as_str(), "window" | "self"))
        .then(|| (object, text(name)))
}

fn window_member(node: &SyntaxNode) -> Option<&SyntaxNode> {
    member_of_window(node)
        .filter(|(_, name)| WINDOW_MEMBERS.contains(&name.as_str()))
        .map(|(object, _)| object)
}

/// The object of `window.addEventListener('resize', ..)` and of its removal.
fn window_event(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let [callee, arguments] = node.children.as_slice() else {
        return None;
    };
    let (object, name) = member_of_window(callee)?;
    let listens = matches!(name.as_str(), "addEventListener" | "removeEventListener");
    let event = text(arguments);
    let event = event.strip_prefix('(')?.split([',', ')']).next()?;
    let event: BTreeSet<&str> = [event.trim_matches(['\'', '"', '`'])].into();
    (listens && WINDOW_EVENTS.iter().any(|known| event.contains(known))).then_some(object)
}
