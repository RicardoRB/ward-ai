//! The sites of a statement: calls, member reads, query parts and validated values.

use crate::domain::syntax::{ASSIGNMENT_PARTS, BRACKETED_PARTS};
use super::super::fstring::{is_f_string, literal_choices, represented};
use super::super::spans::within;
use super::super::syntax::{is_token, text};
use super::calls::{call_site, opens, represented as represented_arguments, represented_operands, spans, values, with_vector};
use super::facts::{Callee, resolve_callee};
use super::literals::is_constant;
use super::fcalls::{FCall, calls as fstring_calls};
use super::imports::Aliases;
use super::query::{operands_of, query_part};
use super::tokens::{join, joined_text};
use super::validated::{SharedValidated, comparison, fixed_lookup, literal_choice, ternary};
use regex::Regex;
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, FlowSites, Span, SyntaxNode};

/// The most arguments of `FIXED.get(key, default)`.
const MAX_GET_ARGUMENTS: usize = 2;

/// The method that percent-encodes the object it is called on.
const ENCODES_RECEIVER: &str = "urlencode";
const HANDLE: &str = "database-handle";
/// The name of a write whose key is an expression: `a[key] = value`.
const DYNAMIC: &str = "<dynamic>";
const OTHER_BODIES: [&str; 6] = [
    "funcdef",
    "classdef",
    "decorated",
    "async_funcdef",
    "lambdef",
    "lambdef_nocond",
];

static LITERAL_KEY: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r#"^(['"])([\w$.-]+)['"]$"#).ok());

static HANDLE_SOURCE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?s)^(?:[A-Za-z_][A-Za-z0-9_.]*\.)?(?:connect|cursor)\(.*\)$").ok()
});

fn repr_site(span: Span) -> FlowSite {
    call_site("repr", "", None, span, vec![span])
}

/// Records the sites of the statements a body adds to its graph.
pub struct Sites {
    imports: Aliases,
    validated: SharedValidated,
    aliases: Aliases,
    collections: HashSet<String>,
    handles: RefCell<HashSet<String>>,
}

/// Walking the tree to find sites.
impl Sites {
    pub fn new(
        imports: Aliases,
        validated: SharedValidated,
        aliases: Aliases,
        collections: HashSet<String>,
    ) -> Self {
        Self {
            imports,
            validated,
            aliases,
            collections,
            handles: RefCell::new(HashSet::new()),
        }
    }

    fn learn(&self, node: &SyntaxNode) {
        let parts = &node.children;
        if node.kind != "expr_stmt" || parts.len() != ASSIGNMENT_PARTS || !is_token(&parts[1], "=") {
            return;
        }
        let target = joined_text(&parts[0]);
        let source = joined_text(&parts[2]);
        let handle = HANDLE_SOURCE
            .as_ref()
            .is_some_and(|pattern| pattern.is_match(&source));
        let mut handles = self.handles.borrow_mut();
        if handle {
            handles.insert(target);
        } else {
            handles.remove(&target);
        }
    }

    fn walk(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        if OTHER_BODIES.contains(&node.kind.as_str()) {
            return;
        }
        self.f_string_calls(node, found);
        found.extend(query_part(node));
        found.extend(comparison(node));
        found.extend(ternary(node));
        found.extend(represented_operands(node).into_iter().map(repr_site));
        let sum = operands_of(node);
        if !sum.is_empty() {
            for operand in sum {
                self.walk(operand, found);
            }
        } else if node.kind == "atom_expr" {
            self.chain(node, found);
        } else {
            for child in &node.children {
                self.walk(child, found);
            }
        }
    }

    fn f_string_calls(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        let word = text(node);
        if !node.children.is_empty() || !is_f_string(word) {
            return;
        }
        let characters: Vec<char> = word.chars().collect();
        for call in fstring_calls(&characters) {
            let span = within(&node.span, &characters, call.from, call.to);
            let callee = resolve_callee(&written(&call.callee), &self.aliases, &self.imports);
            let arguments = call
                .arguments
                .iter()
                .map(|(from, to)| within(&node.span, &characters, *from, *to))
                .collect();
            found.extend(encoded_field_receiver(&call, &characters, &node.span));
            found.push(self.f_string_site(&callee, span, arguments));
        }
        // a field written `{value!r}` or `{value!a}` holds repr(value) or ascii(value)
        for (from, to) in represented(&characters) {
            let span = within(&node.span, &characters, from, to);
            found.push(call_site("repr", "", None, span, vec![span]));
        }
        for (from, to) in literal_choices(&characters) {
            found.push(literal_choice(within(&node.span, &characters, from, to)));
        }
    }

    fn f_string_site(&self, callee: &Callee, span: Span, arguments: Vec<Span>) -> FlowSite {
        let imported = if callee.qualifier.is_empty() {
            self.imports.get(&callee.name)
        } else {
            None
        };
        let Some(imported) = imported else {
            return FlowSite {
                receiver_type: self.validated.receiver_of(&callee.qualifier).map(Into::into),
                ..call_site(&callee.name, &callee.qualifier, None, span, arguments)
            };
        };
        let dot = imported.rfind('.');
        let module = &imported[..dot.unwrap_or(0)];
        FlowSite {
            receiver_type: (!module.is_empty()).then(|| module.into()),
            ..call_site(
                &imported[dot.map_or(0, |at| at + 1)..],
                "",
                None,
                span,
                arguments,
            )
        }
    }

    /// The write `target[key] = value`: a member write named after the key when it is a string
    /// literal, else `<dynamic>`; argument 0 is the value and argument 1 the key, so the write
    /// stores nothing into the target and a sink reads both.
    fn subscript_write(&self, node: &SyntaxNode) -> Option<FlowSite> {
        let parts = &node.children;
        if node.kind != "expr_stmt" || parts.len() != ASSIGNMENT_PARTS || !is_token(&parts[1], "=") {
            return None;
        }
        let mut atom = &parts[0];
        while atom.kind != "atom_expr" && atom.children.len() == 1 {
            atom = &atom.children[0];
        }
        let (last, head) = atom.children.split_last()?;
        if atom.kind != "atom_expr" || head.is_empty() || !opens(last, "[") || last.children.len() != BRACKETED_PARTS {
            return None;
        }
        let key = &last.children[1];
        let mut chain = Chain::new(&head[0]);
        for trailer in &head[1..] {
            if opens(trailer, "(") || opens(trailer, "[") {
                chain.after_call(trailer);
            } else {
                chain.member(trailer);
            }
        }
        let written = joined_text(key);
        let name = LITERAL_KEY
            .as_ref()
            .and_then(|pattern| pattern.captures(&written))
            .map_or_else(|| DYNAMIC.to_owned(), |found| found[2].to_owned());
        Some(FlowSite {
            kind: FlowSiteKind::MemberWrite,
            name: name.into(),
            receiver_type: self.validated.receiver_of(&chain.path).map(Into::into),
            qualifier: chain.path.into(),
            annotations: Default::default(),
            arguments: vec![parts[2].span, key.span].into(),
            span: node.span,
        })
    }
}

/// Sites of attribute chains and calls.
impl Sites {
    fn chain(&self, node: &SyntaxNode, found: &mut Vec<FlowSite>) {
        let mut parts: Vec<&SyntaxNode> = node.children.iter().collect();
        if parts.first().is_some_and(|first| text(first) == "await") {
            parts.remove(0);
        }
        let Some(atom) = parts.first().copied() else {
            return;
        };
        self.walk(atom, found);
        let mut chain = Chain::new(atom);
        for index in 1..parts.len() {
            let called_next = index + 1 < parts.len() && opens(parts[index + 1], "(");
            self.step(&mut chain, parts[index], called_next, found);
        }
    }

    fn step(
        &self,
        chain: &mut Chain,
        trailer: &SyntaxNode,
        called_next: bool,
        found: &mut Vec<FlowSite>,
    ) {
        if opens(trailer, "(") {
            let arguments = values(trailer);
            for value in &arguments {
                self.walk(value, found);
            }
            found.extend(self.call(chain, &arguments, trailer));
            found.extend(encoded_receiver(chain, trailer));
            found.extend(self.fixed_get(chain, &arguments));
            // an argument printed by a `%r` placeholder is written as its representation
            // `log(level, format, ...)` takes its format second
            let format_at = usize::from(chain.name == "log").min(arguments.len());
            found.extend(represented_arguments(&arguments[format_at..]).into_iter().map(repr_site));
            chain.after_call(trailer);
        } else if opens(trailer, "[") {
            for child in &trailer.children {
                self.walk(child, found);
            }
            found.extend(self.fixed_index(chain, trailer));
            chain.after_call(trailer);
        } else {
            chain.member(trailer);
            if !called_next {
                found.push(self.read(chain));
            }
        }
    }

    /// The key of `FIXED[key]`: a lookup in a fixed collection gives one of its values, never the key.
    fn fixed_index(&self, chain: &Chain, trailer: &SyntaxNode) -> Option<FlowSite> {
        let keys: Vec<Span> = trailer
            .children
            .iter()
            .filter(|child| !is_token(child, "[") && !is_token(child, "]"))
            .map(|child| child.span)
            .collect();
        (self.collections.contains(&chain.path) && !keys.is_empty())
            .then(|| fixed_lookup(trailer.span, keys))
    }

    /// The key of `FIXED.get(key)` or `FIXED.get(key, literal)`.
    fn fixed_get(&self, chain: &Chain, arguments: &[&SyntaxNode]) -> Option<FlowSite> {
        let first = arguments.first()?;
        let literal_default = arguments.len() < MAX_GET_ARGUMENTS + 1
            && arguments
                .get(1)
                .is_none_or(|default| is_constant(&joined_text(default)));
        (chain.name == "get" && self.collections.contains(&chain.qualifier) && literal_default)
            .then(|| fixed_lookup(first.span, vec![first.span]))
    }

    fn read(&self, chain: &Chain) -> FlowSite {
        FlowSite {
            kind: FlowSiteKind::MemberRead,
            name: chain.name.clone().into(),
            qualifier: chain.qualifier.clone().into(),
            receiver_type: self.validated.receiver_of(&chain.qualifier).map(Into::into),
            annotations: Default::default(),
            arguments: Default::default(),
            span: chain.span(),
        }
    }

    fn call(
        &self,
        chain: &Chain,
        arguments: &[&SyntaxNode],
        trailer: &SyntaxNode,
    ) -> Vec<FlowSite> {
        if chain.name.is_empty() {
            return Vec::new();
        }
        let written = Callee {
            name: chain.name.clone(),
            qualifier: chain.qualifier.clone(),
        };
        let callee = resolve_callee(&written, &self.aliases, &self.imports);
        let imported = if callee.qualifier.is_empty() {
            self.imports.get(&chain.name)
        } else {
            None
        };
        if let Some(imported) = imported {
            let dot = imported.rfind('.');
            let module = dot.map_or("", |at| &imported[..at]);
            let site = call_site(
                &imported[dot.map_or(0, |at| at + 1)..],
                "",
                (!module.is_empty()).then(|| module.to_owned()),
                chain.span(),
                spans(module, arguments, trailer),
            );
            return with_vector(site, arguments, trailer);
        }
        let receiver = self
            .validated
            .receiver_of(&callee.qualifier)
            .or_else(|| {
                self.handles
                    .borrow()
                    .contains(&callee.qualifier)
                    .then(|| HANDLE.to_owned())
            })
            .or_else(|| self.validated.own(&callee.qualifier, &callee.name));
        let site = call_site(
            &callee.name,
            &callee.qualifier,
            receiver.clone(),
            chain.span(),
            spans(receiver.as_deref().unwrap_or(""), arguments, trailer),
        );
        with_vector(site, arguments, trailer)
    }
}

impl FlowSites for Sites {
    fn of(&self, node: &SyntaxNode) -> Vec<FlowSite> {
        let mut found = Vec::new();
        self.walk(node, &mut found);
        self.validated.add(node, &mut found);
        found.extend(self.subscript_write(node));
        self.learn(node);
        found
    }
}

fn written(callee: &str) -> Callee {
    let dot = callee.rfind('.');
    Callee {
        name: callee[dot.map_or(0, |at| at + 1)..].to_owned(),
        qualifier: dot.map_or_else(String::new, |at| callee[..at].to_owned()),
    }
}

/// The receiver of `receiver.urlencode()`, which the call percent-encodes; with an argument such
/// as `safe=` some characters are left as they are.
fn encoded_receiver(chain: &Chain, trailer: &SyntaxNode) -> Option<FlowSite> {
    let receiver = chain.receiver?;
    (chain.name == ENCODES_RECEIVER && trailer.children.len() == BRACKETED_PARTS - 1).then(|| encoded(receiver))
}

/// The same for a call inside an f-string.
fn encoded_field_receiver(call: &FCall, characters: &[char], token: &Span) -> Option<FlowSite> {
    let (receiver, name) = call.callee.rsplit_once('.')?;
    let empty = characters.get(call.to + 1) == Some(&')');
    (name == ENCODES_RECEIVER && empty).then(|| encoded(within(token, characters, call.from, call.from + receiver.chars().count())))
}

fn encoded(receiver: Span) -> FlowSite {
    FlowSite {
        kind: FlowSiteKind::Validated,
        name: "encoded-receiver".into(),
        qualifier: Default::default(),
        receiver_type: None,
        annotations: Default::default(),
        arguments: vec![receiver].into(),
        span: receiver,
    }
}

/// The expression `a.b(...)[...]` read so far: where it starts and ends, and its last name.
struct Chain {
    start: Span,
    end: Span,
    path: String,
    name: String,
    qualifier: String,
    /// What stands before the last member name.
    receiver: Option<Span>,
}

impl Chain {
    fn new(atom: &SyntaxNode) -> Self {
        let path = joined_text(atom);
        let plain = atom.children.len() == 1 && atom.children[0].kind == "name";
        Self {
            start: atom.span,
            end: atom.span,
            name: if plain { path.clone() } else { String::new() },
            path,
            qualifier: String::new(),
            receiver: None,
        }
    }

    fn member(&mut self, trailer: &SyntaxNode) {
        let word = trailer
            .children
            .last()
            .map_or_else(String::new, joined_text);
        self.qualifier = self.path.clone();
        self.path = format!("{}.{word}", self.path);
        self.name = word;
        // the end is still that of what stands before this member
        self.receiver = Some(self.span());
        self.end = trailer.span;
    }

    fn after_call(&mut self, trailer: &SyntaxNode) {
        self.path.push_str(&joined_text(trailer));
        self.name = String::new();
        self.qualifier = self.path.clone();
        self.end = trailer.span;
    }

    fn span(&self) -> Span {
        join(self.start, self.end)
    }
}
