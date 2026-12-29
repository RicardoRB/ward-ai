//! The flow sites of a C# statement: each call and creation, each member read that is not
//! called, and each assignment to a member, with the type of the receiver when it is known.

use super::members::TypeUsings;
use super::types::{inferred_locals, is_plain, predefined_types, simple, variable_names};
use crate::domain::syntax::{
    OTHER_BODIES, arguments_of, between, child, is_assignment, name_text, sole_descendant, text,
};
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, FlowSites, Span, SyntaxNode};

const PRIMARY: &str = "primary_expression";

/// The name of the site of a call that removes the line breaks of its receiver; a taint specification
/// names it as a sanitizer, because a sanitizer cleans the arguments of its site and the receiver is the text.
pub const LINE_BREAKS_STRIPPED: &str = "<line-breaks-stripped>";

/// What the body knows about a call that may leave it, which the engine reads as annotations.
#[derive(Default)]
struct Outward {
    usings: TypeUsings,
    /// The variables of the body and the typed members of this part.
    names: HashSet<String>,
    predefined: HashMap<String, String>,
    /// The call that gave each `var` local its value, as `Type#name/arity`.
    returned: HashMap<String, String>,
}

/// Whether the call `name(arguments)` removes line breaks: `ReplaceLineEndings`, or `Replace` of a
/// literal that holds a line feed or a carriage return.
fn strips_line_breaks(name: &str, arguments: &[&SyntaxNode]) -> bool {
    match name {
        "ReplaceLineEndings" => true,
        "Replace" => arguments.first().is_some_and(|first| {
            let literal = text(first);
            (literal.starts_with('"') || literal.starts_with('\'')) && (literal.contains("\\n") || literal.contains("\\r"))
        }),
        _ => false,
    }
}

/// The flow sites of one body, whose typed locals are `types`.
pub struct CSharpFlowSites {
    types: HashMap<String, String>,
    scope: String,
    methods: HashSet<String>,
    outward: Outward,
}

impl CSharpFlowSites {
    /// The sites of a body whose typed parameters and locals are `types`.
    #[must_use]
    pub fn new(types: HashMap<String, String>) -> Self {
        Self { types, scope: String::new(), methods: HashSet::new(), outward: Outward::default() }
    }

    /// The same sites inside the type `scope`, which declares `methods`: a bare call of one of them
    /// has that type as its receiver.
    #[must_use]
    pub fn within(mut self, scope: &str, methods: &HashSet<String>) -> Self {
        scope.clone_into(&mut self.scope);
        self.methods.clone_from(methods);
        self
    }

    /// The same sites, which also say how each call can reach another file.
    #[must_use]
    pub fn calling_out(mut self, usings: &TypeUsings, members: &HashMap<String, String>, parameters: Option<&SyntaxNode>, body: &SyntaxNode) -> Self {
        self.outward.usings.clone_from(usings);
        self.outward.names = variable_names(parameters, body);
        self.outward.names.extend(members.keys().cloned());
        self.outward.predefined = predefined_types(parameters, body);
        let mut inferred = Vec::new();
        inferred_locals(body, &mut inferred);
        for (name, value) in inferred {
            if let Some(made) = self.made_by(value) {
                self.outward.returned.insert(name, made);
            }
        }
        self
    }

    /// The call whose result is the whole of `value`, awaited or not.
    fn made_by(&self, value: &SyntaxNode) -> Option<String> {
        let mut current = value;
        while current.kind != PRIMARY {
            current = match current.children.as_slice() {
                [only] => only,
                [word, awaited] if text(word) == "await" => awaited,
                _ => return None,
            };
        }
        let call = self.of(current).into_iter().rfind(|site| site.kind == FlowSiteKind::Call && site.span == current.span)?;
        Some(key(&call))
    }

    /// The type of a typed local, or the last name of a qualifier that names a type.
    fn receiver(&self, qualifier: &str) -> Option<String> {
        let found = self.types.get(qualifier).cloned().or_else(|| simple(qualifier))?;
        Some(self.outward.usings.aliases.get(&found).cloned().unwrap_or(found))
    }

    /// The annotations of the call `site`, whose receiver `chain` is.
    fn lookup(&self, site: &FlowSite, chain: &Chain) -> Vec<String> {
        let mut notes = vec!["ward:lookup".to_owned()];
        let qualifier = chain.qualifier.as_str();
        let name = qualifier.strip_prefix("this.").or_else(|| qualifier.strip_prefix("base.")).unwrap_or(qualifier);
        if !chain.member || matches!(qualifier, "this" | "base") {
            if chain.member || !self.methods.contains(&chain.name) {
                notes.push(if qualifier == "base" { "ward:base" } else { "ward:inherited" }.to_owned());
                let statics = self.outward.usings.statics.iter().filter(|_| !chain.member);
                notes.extend(statics.map(|imported| format!("ward:static:{imported}")));
            }
            return notes;
        }
        if is_plain(name) && !self.outward.names.contains(name) {
            notes.push(format!("ward:field:{name}"));
        }
        if let Some(made) = self.outward.returned.get(qualifier) {
            notes.push(format!("ward:returned:{made}"));
        } else if let Some(made) = chain.made.as_ref().filter(|_| qualifier.ends_with("()")) {
            notes.push(format!("ward:returned:{made}"));
        }
        if let Some(written) = self.outward.predefined.get(qualifier).map(String::as_str).or(site.receiver_type.as_deref()) {
            notes.push(format!("ward:written:{written}"));
        }
        let at = chain.receiver;
        notes.push(format!("ward:receiver:{},{},{},{},{},{}", at.start_line(), at.start_column(), at.end_line(), at.end_column(), at.start_offset(), at.end_offset()));
        notes
    }

    fn walk(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        if OTHER_BODIES.contains(&node.kind.as_str()) {
            return;
        }
        if node.kind == PRIMARY {
            self.chain(node, false, false, found);
        } else if is_assignment(node) {
            self.assignment(node, found);
        } else {
            for c in &node.children {
                self.walk(c, found);
            }
        }
    }

    /// An assignment to a member is a write site whose argument is the assigned value.
    fn assignment(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        let target = &node.children[0];
        let value = &node.children[2];
        let Some(target_chain) = sole_descendant(target, PRIMARY) else {
            for c in &node.children {
                self.walk(c, found);
            }
            return;
        };
        let written = self.chain(target_chain, false, true, found);
        self.walk(value, found);
        if written.member && !written.qualifier.is_empty() {
            found.push(FlowSite {
                kind: FlowSiteKind::MemberWrite,
                receiver_type: self.receiver(&written.qualifier).map(Into::into),
                name: written.name.into(),
                qualifier: written.qualifier.into(),
                annotations: Default::default(),
                arguments: vec![value.span].into(),
                span: between(&target.span, &node.span),
            });
        }
    }

    fn creation(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        let arguments = arguments_of(&node.children);
        for c in &node.children {
            self.walk(c, found);
        }
        if let Some(created) = child(node, "type_").and_then(|t| simple(&text(t))) {
            found.push(self.site(created, String::new(), &arguments, node.span));
        }
    }

    fn site(&self, name: String, qualifier: String, arguments: &[&SyntaxNode], span: Span) -> FlowSite {
        FlowSite {
            kind: FlowSiteKind::Call,
            name: name.into(),
            receiver_type: self.receiver(&qualifier).map(Into::into),
            qualifier: qualifier.into(),
            annotations: Default::default(),
            arguments: arguments.iter().map(|a| a.span).collect(),
            span,
        }
    }
}

/// Reading the chain of member accesses and calls of an expression.
impl CSharpFlowSites {
    /// A primary expression: each `.name` not called is a read, each call a site.
    fn chain(&self, node: &SyntaxNode, called: bool, target: bool, found: &mut Vec<FlowSite>) -> Chain {
        let parts = &node.children;
        let first = &parts[0];
        let callee = parts.len() > 1 && text(&parts[1]) == "(";
        let mut inner = if first.kind == PRIMARY {
            self.chain(first, callee, false, found)
        } else {
            self.primary(first, found)
        };
        if parts.len() > 1 {
            self.follow(&mut inner, parts, called, target, found);
        }
        inner
    }

    fn primary(&self, first: &SyntaxNode, found: &mut Vec<FlowSite>) -> Chain {
        if first.kind == "simple_name" {
            return Chain::named(first, name_text(first));
        }
        if first.kind == "object_creation_expression" {
            self.creation(first, found);
            return Chain::new(first.span, "()".to_owned(), String::new());
        }
        if first.kind == "base_access"
            && let Some(member) = child(first, "identifier")
        {
            let mut chain = Chain::new(first.children[0].span, "base".to_owned(), String::new());
            chain.member(text(member), member.span);
            return chain;
        }
        self.walk(first, found);
        Chain::named(first, text(first))
    }

    fn follow(
        &self,
        inner: &mut Chain,
        parts: &[SyntaxNode],
        called: bool,
        target: bool,
        found: &mut Vec<FlowSite>,
    ) {
        let next = &parts[1];
        let last = parts[parts.len() - 1].span;
        match text(next).as_str() {
            "(" => self.call(inner, parts, found),
            "[" => {
                for part in &parts[2..] {
                    self.walk(part, found);
                }
                inner.opaque(last, "[]");
            }
            "." | "?" => self.member(inner, parts, called, target, found),
            _ => inner.end = between(&inner.start, &next.span),
        }
    }

    fn member(
        &self,
        chain: &mut Chain,
        parts: &[SyntaxNode],
        called: bool,
        target: bool,
        found: &mut Vec<FlowSite>,
    ) {
        let receiver = chain.span();
        let qualifier = chain.path.clone();
        let name = parts
            .iter()
            .find(|p| p.kind == "identifier")
            .unwrap_or(&parts[parts.len() - 1]);
        chain.member(text(name), name.span);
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

    fn call(&self, chain: &mut Chain, parts: &[SyntaxNode], found: &mut Vec<FlowSite>) {
        let arguments = arguments_of(parts);
        for argument in &arguments {
            self.walk(argument, found);
        }
        let last = parts[parts.len() - 1].span;
        if !chain.name.is_empty() {
            let span = between(&chain.start, &last);
            let mut site = self.site(chain.name.clone(), chain.qualifier.clone(), &arguments, span);
            if !chain.member && self.methods.contains(&chain.name) {
                site.receiver_type = Some(self.scope.clone().into());
            }
            site.annotations = self.lookup(&site, chain).into();
            chain.made = Some(key(&site));
            found.push(site);
            if chain.member && strips_line_breaks(&chain.name, &arguments) {
                found.push(FlowSite {
                    kind: FlowSiteKind::Call,
                    name: LINE_BREAKS_STRIPPED.into(),
                    receiver_type: None,
                    qualifier: Default::default(),
                    annotations: Default::default(),
                    arguments: vec![chain.receiver].into(),
                    span,
                });
            }
        }
        chain.opaque(last, "()");
    }
}

impl FlowSites for CSharpFlowSites {
    fn of(&self, node: &SyntaxNode) -> Vec<FlowSite> {
        let mut found = Vec::new();
        self.walk(node, &mut found);
        found
    }
}

/// A call as `Type#name/arity`, with no type when the receiver's is not known.
fn key(site: &FlowSite) -> String {
    format!("{}#{}/{}", site.receiver_type.as_deref().unwrap_or(""), site.name, site.arguments.len())
}

/// The running state of one primary expression and its postfixes.
struct Chain {
    start: Span,
    end: Span,
    path: String,
    name: String,
    qualifier: String,
    member: bool,
    /// The text the current member is read from.
    receiver: Span,
    /// The last call of the chain, as `Type#name/arity`.
    made: Option<String>,
}

impl Chain {
    fn new(span: Span, path: String, name: String) -> Self {
        Self {
            start: span,
            end: span,
            path,
            name,
            qualifier: String::new(),
            member: false,
            receiver: span,
            made: None,
        }
    }

    fn named(node: &SyntaxNode, text: String) -> Self {
        let name = if is_plain(&text) && text != "this" { text.clone() } else { String::new() };
        Self::new(node.span, text, name)
    }

    fn member(&mut self, word: String, span: Span) {
        self.receiver = self.span();
        self.qualifier = self.path.clone();
        self.path = format!("{}.{word}", self.path);
        self.name = word;
        self.end = span;
        self.member = true;
    }

    fn opaque(&mut self, span: Span, suffix: &str) {
        self.path.push_str(suffix);
        self.name.clear();
        self.qualifier.clone_from(&self.path);
        self.end = span;
        self.member = false;
    }

    fn span(&self) -> Span {
        between(&self.start, &self.end)
    }
}
