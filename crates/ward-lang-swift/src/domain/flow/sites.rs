//! The flow sites of a Swift statement, as `SwiftFlowSites`, `SwiftCallArguments` and
//! `SwiftReceivers` record them: each call, each member read that is not called, and each
//! assignment to a member, with the type of the receiver when it is known.

use super::globals::{self, Callable};
use super::proofs::Proofs;
use super::syntax::{OTHER_BODIES, between, child, children, is_plain, is_type_name, plain_text, text};
use crate::domain::scopes::expressions::assigns_to;
use std::collections::HashMap;
use std::rc::Rc;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, FlowSites, Span, SyntaxNode, DECLARED_IN, DECLARED_IN_SELF, ON_VALUE};

const POSTFIX: &str = "postfix_expression";
const CALL_CLAUSE: &str = "function_call_argument_clause";
const TRAILING_CLOSURE: &str = "trailing_closure";
const LABEL: &str = "label";
const SHARED: [&str; 7] = ["default", "shared", "standard", "current", "main", "general", "processInfo"];

/// The flow sites of one body, whose typed parameters and locals are `types`.
pub struct SwiftFlowSites {
    types: HashMap<String, String>,
    calls: Callable,
    /// The types that the properties of the file are declared of, by name.
    fields: Rc<HashMap<String, Vec<String>>>,
    /// Where the body has proved a value.
    proofs: Proofs,
}

/// A postfix chain read so far: its path, the name it ends in and what qualifies that name.
struct Chain {
    start: Span,
    end: Span,
    path: String,
    name: String,
    qualifier: String,
    member: bool,
}

impl Chain {
    fn primary(node: &SyntaxNode) -> Self {
        let text = plain_text(node);
        let name = if is_plain(&text) && text != "self" { text.clone() } else { String::new() };
        let path = if text == "self" { "this".to_owned() } else { text };
        Self { start: node.span, end: node.span, path, name, qualifier: String::new(), member: false }
    }

    fn member(&mut self, word: String, span: Span) {
        self.qualifier = self.path.clone();
        self.path = format!("{}.{word}", self.path);
        self.name = word;
        self.end = span;
        self.member = true;
    }

    fn opaque(&mut self, span: Span, suffix: &str) {
        self.path.push_str(suffix);
        self.name = String::new();
        self.qualifier = self.path.clone();
        self.end = span;
        self.member = false;
    }

    fn span(&self) -> Span {
        between(&self.start, &self.end)
    }
}

impl SwiftFlowSites {
    /// The sites of a body whose typed parameters and locals are `types`.
    pub(super) const fn new(types: HashMap<String, String>, calls: Callable, fields: Rc<HashMap<String, Vec<String>>>, proofs: Proofs) -> Self {
        Self { types, calls, fields, proofs }
    }

    /// The type a qualifier names: a type, a shared instance, a new instance or a typed local.
    fn receiver(&self, qualifier: &str) -> Option<String> {
        if qualifier.is_empty() {
            return None;
        }
        if is_type_name(qualifier) {
            return Some(qualifier.to_owned());
        }
        if let Some((owner, member)) = qualifier.split_once('.')
            && is_type_name(owner)
            && SHARED.contains(&member)
        {
            return Some(owner.to_owned());
        }
        if let Some(owner) = qualifier.strip_suffix("()")
            && is_type_name(owner)
        {
            return Some(owner.to_owned());
        }
        self.types.get(qualifier).cloned()
    }

    /// The marks of a call on the value `written`, whose type is not known: the types that the
    /// properties of that name are declared of.
    fn on_value(&self, written: &str) -> Vec<String> {
        let name = written.strip_prefix("this.").unwrap_or(written);
        let declared = self.fields.get(name).map_or(&[][..], Vec::as_slice);
        let none = declared.is_empty().then(String::new);
        declared.iter().chain(&none).map(|type_| format!("{ON_VALUE}{type_}")).collect()
    }

    fn walk(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        if OTHER_BODIES.contains(&node.kind.as_str()) {
            return;
        }
        match node.kind.as_str() {
            POSTFIX => {
                self.chain(node, false, false, found);
            }
            "expression" => self.expression(node, found),
            _ => node.children.iter().for_each(|c| self.walk(c, found)),
        }
    }

    /// An assignment to a member is a write site whose argument is the assigned value.
    fn expression(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        let target = child(node, "prefix_expression");
        let operators = child(node, "binary_expressions");
        let (Some(target), Some(operators), Some(target_chain)) = (target, operators, target.and_then(|t| child(t, POSTFIX)))
        else {
            return node.children.iter().for_each(|c| self.walk(c, found));
        };
        if !assigns_to(operators) {
            return node.children.iter().for_each(|c| self.walk(c, found));
        }
        let written = self.chain(target_chain, false, true, found);
        node.children.iter().filter(|c| !std::ptr::eq(*c, target)).for_each(|c| self.walk(c, found));
        let value = child(operators, "binary_expression").and_then(|first| child(first, "prefix_expression"));
        if written.member
            && !written.qualifier.is_empty()
            && let Some(value) = value
        {
            found.push(FlowSite {
                kind: FlowSiteKind::MemberWrite,
                receiver_type: self.receiver(&written.qualifier).map(Into::into),
                name: written.name.into(),
                qualifier: written.qualifier.into(),
                annotations: Default::default(),
                arguments: vec![between(&value.span, &node.span)].into(),
                span: between(&target.span, &node.span),
            });
        }
    }

    fn chain(&self, node: &SyntaxNode, called: bool, target: bool, found: &mut Vec<FlowSite>) -> Chain {
        let parts = &node.children;
        let Some(first) = parts.first().filter(|first| first.kind == POSTFIX) else {
            if let Some(first) = parts.first() {
                self.walk(first, found);
                return Chain::primary(first);
            }
            return Chain::primary(node);
        };
        let next = parts.get(1);
        let mut inner = self.chain(first, is_callee(next, called), false, found);
        if let Some(next) = next {
            self.follow(&mut inner, parts, next, called, target, found);
        }
        inner
    }

    fn follow(&self, chain: &mut Chain, parts: &[SyntaxNode], next: &SyntaxNode, called: bool, target: bool, found: &mut Vec<FlowSite>) {
        match next.kind.as_str() {
            CALL_CLAUSE => {
                let arguments = arguments(next);
                arguments.iter().for_each(|a| self.walk(a, found));
                if !chain.name.is_empty() {
                    let spans = arguments.iter().map(|a| a.span).collect();
                    found.push(self.site(chain, &arguments, spans, &next.span));
                }
                chain.opaque(next.span, "()");
            }
            TRAILING_CLOSURE => {
                self.walk(next, found);
                if !chain.name.is_empty() {
                    found.push(self.site(chain, &[], vec![next.span], &next.span));
                }
                chain.opaque(next.span, "()");
            }
            "'.'" => self.member(chain, parts, called, target, found),
            "'['" => {
                parts.iter().skip(2).for_each(|p| self.walk(p, found));
                if let Some(last) = parts.last() {
                    chain.opaque(last.span, "[]");
                }
            }
            _ => chain.end = between(&chain.start, &next.span),
        }
    }

    fn member(&self, chain: &mut Chain, parts: &[SyntaxNode], called: bool, target: bool, found: &mut Vec<FlowSite>) {
        let Some(word) = parts.last() else { return };
        let receiver = chain.span();
        let qualifier = chain.path.clone();
        chain.member(text(parts.get(2).unwrap_or(word)), word.span);
        if !called && !target {
            found.push(FlowSite {
                kind: FlowSiteKind::MemberRead,
                name: chain.name.clone().into(),
                receiver_type: self.receiver(&qualifier).map(Into::into),
                qualifier: qualifier.into(),
                annotations: Default::default(),
                arguments: vec![receiver].into(),
                span: chain.span(),
            });
        }
    }

    fn site(&self, chain: &Chain, arguments: &[SyntaxNode], spans: Vec<Span>, end: &Span) -> FlowSite {
        let receiver_type = if !chain.member && chain.qualifier.is_empty() && self.calls.is_global(&chain.name) {
            Some(globals::OWNER.to_owned())
        } else {
            self.receiver(&chain.qualifier)
        };
        // where the project may declare what is called: the named type, or else the enclosing one
        let own = chain.qualifier == "this" || !chain.member && chain.qualifier.is_empty();
        // a nested type written in full, `Outer.Inner`
        let nested = chain.qualifier.split('.').all(is_type_name).then_some(chain.qualifier.as_str());
        let declared_in = receiver_type.as_deref().or(nested).or(own.then_some(DECLARED_IN_SELF)).filter(|_| self.calls.knows_project());
        let value = self.calls.knows_project() && chain.member && !own && !chain.qualifier.is_empty() && nested.is_none() && receiver_type.is_none();
        let annotations = declared_in.map(|named| format!("{DECLARED_IN}{named}")).into_iter();
        FlowSite {
            kind: FlowSiteKind::Call,
            name: call_name(&chain.name, &chain.qualifier, arguments).into(),
            qualifier: chain.qualifier.clone().into(),
            annotations: annotations.chain(if value { self.on_value(&chain.qualifier) } else { Vec::new() }).map(Into::into).collect(),
            receiver_type: receiver_type.map(Into::into),
            arguments: spans.into(),
            span: between(&chain.start, end),
        }
    }
}

impl FlowSites for SwiftFlowSites {
    fn of(&self, node: &SyntaxNode) -> Vec<FlowSite> {
        let mut found = Vec::new();
        self.walk(node, &mut found);
        found.extend(self.proofs.within(node.span).cloned());
        found
    }
}

/// Whether the part after a chain calls it.
fn is_callee(next: Option<&SyntaxNode>, called: bool) -> bool {
    next.is_some_and(|next| {
        next.kind == CALL_CLAUSE || next.kind == TRAILING_CLOSURE || called && next.kind == "postfix_operator"
    })
}

/// The argument values of a call, each with the label it is passed under.
fn arguments(clause: &SyntaxNode) -> Vec<SyntaxNode> {
    let Some(list) = child(clause, "function_call_argument_list") else { return Vec::new() };
    children(list, "function_call_argument").map(labelled).collect()
}

fn labelled(argument: &SyntaxNode) -> SyntaxNode {
    let Some(value) = child(argument, "expression") else { return argument.clone() };
    let mut value = value.clone();
    if let Some(label) = child(argument, "label_identifier") {
        value.fields = [(LABEL.to_owned(), text(label))].into();
    }
    value
}

/// The name of a call; an initializer of a type is named by the label of its first argument.
fn call_name(name: &str, qualifier: &str, arguments: &[SyntaxNode]) -> String {
    let label = arguments.first().and_then(|first| first.fields.get(LABEL)).filter(|label| !label.is_empty());
    match label {
        Some(label) if qualifier.is_empty() && is_type_name(name) => format!("{name}({label}:)"),
        _ => name.to_owned(),
    }
}
